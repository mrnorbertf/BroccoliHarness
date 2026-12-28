// The installer owns all writes. The wizard only constructs and confirms arguments.

#[cfg(unix)]
mod unix {
    use std::{
        env, fs,
        io::{self, IsTerminal, Read, Write},
        os::fd::{AsFd, AsRawFd},
        path::{Path, PathBuf},
        process::{Command, Stdio},
        sync::LazyLock,
    };

    use anyhow::{Context, Result, ensure};
    use indexmap::IndexSet;
    use regex::Regex;
    use serde_json::Value;

    const AGENTS: &[Choice<'static>] = &[
        Choice("codex", "Codex"),
        Choice("claude", "Claude Code"),
        Choice("cursor", "Cursor"),
        Choice("other", "Other (AGENTS.md)"),
    ];
    const COMPONENTS: &[Choice<'static>] = &[
        Choice("starter", "React and Rust reference project"),
        Choice("engine", "Workflow engine"),
        Choice("skills", "Broccoli skills"),
    ];

    #[derive(Debug)]
    struct Cancelled;

    impl std::fmt::Display for Cancelled {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("Installation cancelled.")
        }
    }

    impl std::error::Error for Cancelled {}

    #[derive(Clone, Copy)]
    struct Choice<'a>(&'a str, &'a str);

    struct Line {
        text: String,
        emphasis: Option<&'static str>,
    }

    impl Line {
        fn styled(text: impl Into<String>, emphasis: &'static str) -> Self {
            Self {
                text: text.into(),
                emphasis: Some(emphasis),
            }
        }
    }

    impl From<&str> for Line {
        fn from(text: &str) -> Self {
            text.to_owned().into()
        }
    }

    impl From<String> for Line {
        fn from(text: String) -> Self {
            Self {
                text,
                emphasis: None,
            }
        }
    }

    fn stty(args: &[&str]) -> io::Result<std::process::Output> {
        Command::new("stty")
            .args(args)
            .stdin(Stdio::inherit())
            .output()
    }

    struct Terminal<'a> {
        input: fs::File,
        output: io::StdoutLock<'a>,
        mode: String,
        rows: usize,
        dynamic: bool,
        color: bool,
    }

    enum Key {
        Up,
        Down,
        Home,
        End,
        Enter,
        Backspace,
        Text(char),
        Redraw,
        Other,
    }

    impl<'a> Terminal<'a> {
        fn open(output: io::StdoutLock<'a>) -> Result<Self> {
            let saved = stty(&["-g"])?;
            ensure!(saved.status.success(), "Cannot read terminal settings");
            let mode = String::from_utf8(saved.stdout)?.trim().to_owned();
            let dynamic = env::var_os("TERM").is_none_or(|term| term != "dumb");
            let color = dynamic && env::var_os("NO_COLOR").is_none();
            let input = fs::File::from(io::stdin().as_fd().try_clone_to_owned()?);
            let terminal = Self {
                input,
                output,
                mode,
                rows: 0,
                dynamic,
                color,
            };
            let raw = stty(&[
                "-icanon", "-echo", "-isig", "-ixon", "min", "1", "time", "0",
            ])?;
            ensure!(raw.status.success(), "Cannot set terminal input mode");
            Ok(terminal)
        }

        fn clear(&mut self) -> io::Result<()> {
            if self.dynamic && self.rows > 0 {
                if self.rows > 1 {
                    write!(self.output, "\x1b[{}A", self.rows - 1)?;
                }
                write!(self.output, "\r\x1b[J")?;
                self.rows = 0;
            }
            Ok(())
        }

        fn dimensions(&self) -> (usize, usize) {
            let mut size = libc::winsize {
                ws_row: 0,
                ws_col: 0,
                ws_xpixel: 0,
                ws_ypixel: 0,
            };
            // The output descriptor stays open and size is a valid writable winsize.
            unsafe { libc::ioctl(self.output.as_raw_fd(), libc::TIOCGWINSZ, &mut size) };
            (
                if size.ws_row == 0 {
                    24
                } else {
                    size.ws_row.into()
                },
                if size.ws_col == 0 {
                    80
                } else {
                    size.ws_col.into()
                },
            )
        }

        fn write(&mut self, lines: &[Line], newline: bool) -> Result<usize> {
            let width = self.dimensions().1.saturating_sub(1).max(8);
            let mut written = 0;
            for entry in lines {
                let mut remaining = entry.text.as_str();
                loop {
                    let limit = remaining.char_indices().nth(width).map(|(index, _)| index);
                    let (part, rest) = if let Some(limit) = limit {
                        let boundary = remaining[..limit]
                            .rfind(' ')
                            .filter(|&last| remaining[..last].chars().count() > width / 2)
                            .unwrap_or(limit);
                        (
                            &remaining[..boundary],
                            Some(remaining[boundary..].trim_start()),
                        )
                    } else {
                        (remaining, None)
                    };
                    if written != 0 {
                        writeln!(self.output)?;
                    }
                    if let Some(style) = entry.emphasis.filter(|_| self.color) {
                        write!(self.output, "\x1b[{style}m{part}\x1b[0m")?;
                    } else {
                        write!(self.output, "{part}")?;
                    }
                    written += 1;
                    let Some(rest) = rest else { break };
                    remaining = rest;
                }
            }
            if newline || !self.dynamic {
                writeln!(self.output)?;
            }
            self.output.flush()?;
            Ok(written)
        }

        fn draw(&mut self, lines: &[Line]) -> Result<()> {
            self.clear()?;
            self.rows = self.write(lines, false)?;
            Ok(())
        }

        fn ready(&self, milliseconds: i32) -> io::Result<bool> {
            let mut fd = libc::pollfd {
                fd: self.input.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            loop {
                // poll reads and updates one initialized descriptor.
                let state = unsafe { libc::poll(&mut fd, 1, milliseconds) };
                if state >= 0 {
                    return Ok(state > 0);
                }
                let error = io::Error::last_os_error();
                if error.kind() != io::ErrorKind::Interrupted {
                    return Err(error);
                }
            }
        }

        fn byte(&mut self) -> Result<u8> {
            let mut byte = [0];
            match self.input.read_exact(&mut byte) {
                Ok(()) => Ok(byte[0]),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe
                    ) =>
                {
                    Err(Cancelled.into())
                }
                Err(error) => Err(error.into()),
            }
        }

        fn key(&mut self) -> Result<Key> {
            let dimensions = self.dimensions();
            while !self.ready(80)? {
                if self.dynamic && self.dimensions() != dimensions {
                    return Ok(Key::Redraw);
                }
            }
            match self.byte()? {
                3 | 4 => Err(Cancelled.into()),
                10 | 13 => Ok(Key::Enter),
                8 | 127 => Ok(Key::Backspace),
                27 => {
                    if !self.ready(40)? {
                        return Err(Cancelled.into());
                    }
                    let lead = self.byte()?;
                    if !matches!(lead, b'[' | b'O') {
                        return Ok(Key::Other);
                    }
                    let mut sequence = Vec::new();
                    for _ in 0..16 {
                        if !self.ready(40)? {
                            break;
                        }
                        let byte = self.byte()?;
                        sequence.push(byte);
                        if (0x40..=0x7e).contains(&byte) {
                            break;
                        }
                    }
                    Ok(match sequence.as_slice() {
                        [b'A'] => Key::Up,
                        [b'B'] => Key::Down,
                        [b'H'] | b"1~" | b"7~" => Key::Home,
                        [b'F'] | b"4~" | b"8~" => Key::End,
                        _ => Key::Other,
                    })
                }
                byte @ 32..=126 => Ok(Key::Text(byte.into())),
                _ => Ok(Key::Other),
            }
        }

        fn one(&mut self, title: &str, choices: &[Choice<'_>]) -> Result<String> {
            let mut value = IndexSet::new();
            self.pick(title, choices, &mut value, false, false, false)?;
            value.into_iter().next().context("Expected one selection")
        }

        fn pick(
            &mut self,
            title: &str,
            choices: &[Choice<'_>],
            selected: &mut IndexSet<String>,
            multi: bool,
            searchable: bool,
            required: bool,
        ) -> Result<()> {
            let mut cursor = 0usize;
            let mut filter = String::new();
            let mut needed = false;
            loop {
                let query = filter.to_ascii_lowercase();
                let visible: Vec<_> = choices
                    .iter()
                    .filter(|Choice(id, label)| {
                        query.is_empty()
                            || format!("{id} {label}")
                                .to_ascii_lowercase()
                                .contains(&query)
                    })
                    .collect();
                let limit = self.dimensions().0.saturating_sub(8).clamp(1, 8);
                let start = cursor
                    .saturating_add(1)
                    .saturating_sub(limit)
                    .min(visible.len().saturating_sub(limit));
                let hint = if multi {
                    "Arrows move, Space toggles, Enter continues"
                } else {
                    "Arrows move, Enter chooses"
                };
                let mut lines = vec![
                    Line::styled(title, "1"),
                    hint.into(),
                    "Esc to cancel".into(),
                ];
                if searchable {
                    lines.push(format!("Filter > {filter}").into());
                    lines.push("Type to filter. Backspace clears a letter.".into());
                }
                for (index, Choice(id, label)) in visible.iter().skip(start).take(limit).enumerate()
                {
                    let active = index + start == cursor;
                    let mark = multi && selected.contains(*id);
                    let cursor = if active { "> " } else { "  " };
                    let check = if multi {
                        if mark { "[x] " } else { "[ ] " }
                    } else {
                        ""
                    };
                    let emphasis = if active {
                        Some(if mark { "1;32" } else { "1;36" })
                    } else {
                        mark.then_some("32")
                    };
                    lines.push(Line {
                        text: format!("{cursor}{check}{label}"),
                        emphasis,
                    });
                }
                if visible.is_empty() {
                    lines.push("  No matches".into());
                }
                if visible.len() > limit {
                    lines.push(
                        format!(
                            "  {}-{} of {}",
                            start + 1,
                            (start + limit).min(visible.len()),
                            visible.len()
                        )
                        .into(),
                    );
                }
                if multi {
                    lines.push(format!("{} selected", selected.len()).into());
                }
                if needed {
                    lines.push("Select at least one option to continue.".into());
                }
                self.draw(&lines)?;
                let current = visible.get(cursor).map(|choice| choice.0);
                match self.key()? {
                    Key::Up => cursor = cursor.saturating_sub(1),
                    Key::Down => {
                        cursor = cursor
                            .saturating_add(1)
                            .min(visible.len().saturating_sub(1))
                    }
                    Key::Home => cursor = 0,
                    Key::End => cursor = visible.len().saturating_sub(1),
                    Key::Text(' ') if multi => {
                        if let Some(id) = current
                            && !selected.shift_remove(id)
                        {
                            selected.insert(id.to_owned());
                        }
                        needed = false;
                    }
                    Key::Enter if multi && (!required || !selected.is_empty()) => break,
                    Key::Enter if multi => needed = true,
                    Key::Enter => {
                        if let Some(id) = current {
                            selected.insert(id.to_owned());
                            break;
                        }
                    }
                    Key::Backspace if searchable => {
                        filter.pop();
                        cursor = 0;
                    }
                    Key::Text(ch) if searchable && filter.len() < 50 => {
                        filter.push(ch);
                        cursor = 0;
                    }
                    _ => {}
                }
            }
            self.clear()?;
            Ok(())
        }

        fn name(&mut self, root: &Path) -> Result<String> {
            static PROJECT: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$").expect("static expression")
            });
            let mut name = String::new();
            let mut message: Option<&str> = None;
            loop {
                let mut view = vec![
                    Line::styled("Name the new project", "1"),
                    "Use lowercase letters, digits and hyphens.".into(),
                    "Enter to continue, Esc to cancel".into(),
                ];
                if let Some(message) = message {
                    view.push(message.into());
                }
                view.push(format!("> {name}").into());
                self.draw(&view)?;
                message = None;
                match self.key()? {
                    Key::Enter if !PROJECT.is_match(&name) => {
                        message = Some("Enter a name such as garden-app.")
                    }
                    Key::Enter if exists(&root.join(&name))? => {
                        message =
                            Some("That directory or file already exists. Choose another name.")
                    }
                    Key::Enter => {
                        self.clear()?;
                        return Ok(name);
                    }
                    Key::Backspace => {
                        name.pop();
                    }
                    Key::Text(ch) if name.len() < 63 => name.push(ch),
                    _ => {}
                }
            }
        }
    }

    impl Drop for Terminal<'_> {
        fn drop(&mut self) {
            let _ = self.clear();
            let _ = self.output.flush();
            let _ = stty(&[&self.mode]);
        }
    }

    fn exists(path: &Path) -> Result<bool> {
        match fs::symlink_metadata(path) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    fn prior_install(root: &Path) -> Result<(Option<Value>, bool)> {
        let project = crate::plan::Project(root);
        if let Some(path) = project.local(".agents/managed.json", false, true)? {
            return Ok((Some(serde_json::from_slice(&fs::read(path)?)?), true));
        }
        if let Some((data, _)) = crate::adopt::installed(root)? {
            return Ok((Some(data), false));
        }
        Ok((None, false))
    }

    fn safe_display(text: &str) -> String {
        let mut safe = String::new();
        for ch in text.chars() {
            if ch.is_control() {
                safe.push_str(&format!("\\x{:02x}", ch as u32));
            } else {
                safe.push(ch);
            }
        }
        safe
    }

    fn agent_defaults(root: &Path) -> Result<IndexSet<String>> {
        let mut selected = IndexSet::new();
        for (name, path) in [
            ("codex", "AGENTS.md"),
            ("claude", "CLAUDE.md"),
            ("cursor", ".cursor"),
        ] {
            if exists(&root.join(path))? {
                selected.insert(name.to_owned());
            }
        }
        if selected.is_empty() {
            selected.insert("codex".into());
        }
        Ok(selected)
    }

    fn skills_catalog() -> Result<Vec<String>> {
        let root = crate::generator::root()?;
        let body = fs::read_to_string(root.join("templates/files.txt"))?;
        let mut ids: Vec<_> = body
            .lines()
            .filter_map(|path| {
                path.strip_prefix(".agents/skills/")?
                    .strip_suffix("/SKILL.md")
            })
            .filter(|id| !id.contains('/'))
            .map(str::to_owned)
            .collect();
        ids.sort();
        Ok(ids)
    }

    fn choose_skills(
        terminal: &mut Terminal<'_>,
        skills: &[String],
        current: &str,
    ) -> Result<String> {
        let recommended = format!("All recommended skills ({})", skills.len());
        let custom = !matches!(current, "none" | "recommended");
        let mut modes = Vec::new();
        if custom {
            modes.push(Choice("keep", "Keep current skills"));
        }
        modes.extend([
            Choice("recommended", &recommended),
            Choice("individual", "Choose individual skills"),
        ]);
        match terminal.one("Choose skills", &modes)?.as_str() {
            "keep" => Ok(current.to_owned()),
            "recommended" => Ok("recommended".into()),
            _ => {
                let choices: Vec<_> = skills
                    .iter()
                    .map(|id| Choice(id, id.strip_prefix("broccoli-").unwrap_or(id)))
                    .collect();
                let mut selected = IndexSet::new();
                if custom {
                    for id in current.split(',') {
                        let id = id.trim();
                        let id = format!("broccoli-{}", id.strip_prefix("broccoli-").unwrap_or(id));
                        ensure!(
                            skills.contains(&id),
                            "Unknown skill {id}. Run broccoli skills"
                        );
                        selected.insert(id);
                    }
                }
                terminal.pick("Select skills", &choices, &mut selected, true, true, false)?;
                if selected.is_empty() {
                    Ok("none".into())
                } else {
                    Ok(selected.into_iter().collect::<Vec<_>>().join(","))
                }
            }
        }
    }

    fn review(
        args: &[String],
        terminal: &mut Terminal<'_>,
        root: &Path,
        skills: &[String],
    ) -> Result<Vec<String>> {
        let new = args.is_empty()
            && terminal.one(
                "Where would you like to install Broccoli?",
                &[
                    Choice("current", "Use the current directory"),
                    Choice("new", "Create a new project"),
                ],
            )? == "new";
        let name = if new {
            Some(terminal.name(root)?)
        } else {
            None
        };
        let destination = name
            .as_ref()
            .map_or_else(|| root.to_path_buf(), |name| root.join(name));
        let (prior, generated) = if new {
            (None, false)
        } else {
            prior_install(root)?
        };
        let current = prior
            .as_ref()
            .and_then(|prior| prior["skills"].as_str())
            .unwrap_or("recommended");
        let current_engine = prior.as_ref().is_none_or(|prior| prior["engine"] != false);
        let choices = if new { COMPONENTS } else { &COMPONENTS[1..] };
        let mut components: IndexSet<_> =
            choices.iter().map(|choice| choice.0.to_owned()).collect();
        if !current_engine {
            components.shift_remove("engine");
        }
        if current == "none" {
            components.shift_remove("skills");
        }
        if prior.is_some() {
            terminal.write(
                &[
                    "Update this installation".into(),
                    "Current components are preselected.".into(),
                    "".into(),
                ],
                true,
            )?;
        }
        let selected = loop {
            if generated {
                let mode = terminal.one(
                    "Generated project · keep workflow and starter",
                    &[
                        Choice("keep", "Keep current skills"),
                        Choice("change", "Choose skills"),
                        Choice("none", "Disable bundled skills"),
                    ],
                )?;
                if mode != "change" {
                    break if mode == "none" {
                        "none".into()
                    } else {
                        current.to_owned()
                    };
                }
                components.insert("skills".into());
            } else {
                terminal.pick(
                    "Choose components",
                    choices,
                    &mut components,
                    true,
                    false,
                    true,
                )?;
            }
            let selection = if components.contains("skills") {
                choose_skills(terminal, skills, current)?
            } else {
                "none".into()
            };
            if !components.contains("starter")
                && !components.contains("engine")
                && selection == "none"
            {
                terminal.write(
                    &[
                        "Choose at least one skill or another component.".into(),
                        "".into(),
                    ],
                    true,
                )?;
            } else {
                break selection;
            }
        };
        let engine = components.contains("engine");
        let starter = components.contains("starter");
        let integrations = if !new && prior.is_none() && engine {
            let mut selected = agent_defaults(root)?;
            terminal.pick(
                "Choose coding agents",
                AGENTS,
                &mut selected,
                true,
                false,
                true,
            )?;
            Some(selected)
        } else {
            None
        };
        let setup = starter
            && terminal.one(
                "Set up the new project?",
                &[
                    Choice("install", "Install the project dependencies"),
                    Choice("skip", "Skip dependency installation for now"),
                ],
            )? == "install";
        let engine_label = match (prior.is_some(), engine) {
            (true, true) => "Enabled",
            (true, false) => "Disabled",
            (false, true) => "Install",
            (false, false) => "Skip",
        };
        let starter_label = if generated {
            "Keep existing app"
        } else if starter {
            "React and Rust"
        } else {
            "Skip"
        };
        let skill_summary = match selected.as_str() {
            "recommended" => format!("All recommended ({})", skills.len()),
            "none" => {
                if prior.is_some() {
                    "Disabled".into()
                } else {
                    "Skip".into()
                }
            }
            ids => safe_display(
                &ids.split(',')
                    .map(|id| id.strip_prefix("broccoli-").unwrap_or(id))
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
        };
        let mut summary = vec![
            Line::styled(
                if prior.is_some() {
                    "Review update"
                } else {
                    "Review installation"
                },
                "1",
            ),
            format!(
                "  Location  {}",
                safe_display(&destination.to_string_lossy())
            )
            .into(),
            format!("  Engine    {engine_label}").into(),
            format!("  Starter   {starter_label}").into(),
            format!("  Skills    {skill_summary}").into(),
        ];
        if let Some(agents) = &integrations {
            let labels: Vec<_> = agents
                .iter()
                .filter_map(|id| {
                    AGENTS
                        .iter()
                        .find(|choice| choice.0 == id)
                        .map(|choice| choice.1)
                })
                .collect();
            summary.push(format!("  Agents    {}", labels.join(", ")).into());
        }
        if starter {
            summary.push(
                format!(
                    "  Setup     {}",
                    if setup {
                        "Install dependencies"
                    } else {
                        "Skip dependency installation"
                    }
                )
                .into(),
            );
        }
        summary.push("".into());
        terminal.write(&summary, true)?;
        let confirmation = terminal.one(
            "Apply these selections?",
            &[
                Choice(
                    "install",
                    if prior.is_some() { "Update" } else { "Install" },
                ),
                Choice("cancel", "Cancel"),
            ],
        )?;
        if confirmation == "cancel" {
            return Err(Cancelled.into());
        }
        if prior.is_some() {
            let mut args = vec!["update".into()];
            if current != selected {
                args.extend(["--skills".into(), selected]);
            }
            if engine != current_engine {
                args.push(if engine { "--engine" } else { "--no-engine" }.into());
            }
            return Ok(args);
        }
        let mut args = match name {
            Some(name) => vec!["create".into(), name],
            None => vec!["init".into(), "--yes".into()],
        };
        args.extend(["--skills".into(), selected]);
        if !engine {
            args.push("--no-engine".into());
        }
        if new && !starter {
            args.extend(["--template".into(), "none".into()]);
        }
        if starter && !setup {
            args.push("--no-install".into());
        }
        if let Some(agents) = integrations {
            args.extend([
                "--agents".into(),
                agents.into_iter().collect::<Vec<_>>().join(","),
            ]);
        }
        Ok(args)
    }

    pub fn choose(args: &[String]) -> Result<Option<Vec<String>>> {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Ok(None);
        }
        if args.first().is_some_and(|command| command != "init") {
            return Ok(None);
        }
        if args.len() > 1 {
            return Ok(None);
        }
        let root: PathBuf = env::current_dir()?.canonicalize()?;
        let skills = skills_catalog()?;
        let mut terminal = Terminal::open(io::stdout().lock())?;
        terminal.write(&[Line::styled("Broccoli setup", "1"), "".into()], true)?;
        match review(args, &mut terminal, &root, &skills) {
            Ok(selection) => Ok(Some(selection)),
            Err(error) if error.is::<Cancelled>() => {
                terminal.clear()?;
                terminal.write(&["Installation cancelled.".into()], true)?;
                Ok(Some(Vec::new()))
            }
            Err(error) => Err(error),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn terminal_summary_escapes_control_characters() {
            assert_eq!(
                safe_display("/sample/\x1b[1H\nnew"),
                "/sample/\\x1b[1H\\x0anew"
            );
        }

        #[test]
        fn ordinary_commands_never_open_the_installer() -> Result<()> {
            assert!(choose(&["create".into(), "demo".into()])?.is_none());
            Ok(())
        }
    }
}

#[cfg(unix)]
pub use unix::choose;

#[cfg(not(unix))]
pub fn choose(_args: &[String]) -> anyhow::Result<Option<Vec<String>>> {
    Ok(None)
}
