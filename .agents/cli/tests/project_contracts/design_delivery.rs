use super::*;

mod skill_design_delivery {
    use super::*;

    fn bundle(root: &Path) {
        for (file, text) in [
            ("DESIGN.md", "# Imported reference"),
            ("theme.css", "@import 'do-not-load.css';"),
            ("variables.css", ":root { --unused: red; }"),
            ("owner.md", "Keep this exact text.\n"),
            ("motion.md", "Do not animate a saved result twice."),
            (
                "tokens.json",
                r##"{"color":{"iris":{"$value":"#3743ab"}}}"##,
            ),
            ("roles.json", r#"{"primary":"iris"}"#),
        ] {
            put(root, &format!("refs/{file}"), text);
        }
    }

    #[test]
    fn design_intake() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        bundle(root);
        let args = ["generator", "create", "portrait", "--design-bundle", "refs"];
        put(root, "refs/tokens.json", "[]");
        run(root, &args, 1);
        assert!(!root.join("portrait").exists());
        bundle(root);
        run(root, &args, 0);
        assert!(read(root, "portrait/apps/web/src/style.css").contains("--primary: #3743ab;"));
        assert!(!read(root, "portrait/apps/web/src/style.css").contains("do-not-load"));
        let generated = root.join("portrait");
        let late = generated.join("design-system/sources/owner.md");
        fs::remove_file(&late).unwrap();
        run(
            &generated,
            &["init", "--yes", "--design-bundle", "../refs", "--dry-run"],
            0,
        );
        assert!(!late.exists());
        run(
            &generated,
            &["init", "--yes", "--design-bundle", "../refs"],
            0,
        );
        assert_eq!(
            fs::read(&late).unwrap(),
            fs::read(root.join("refs/owner.md")).unwrap()
        );
        let adopted = root.join("existing");
        put(&adopted, "DESIGN.md", "Owner decisions");
        let init = [
            "init",
            "--design-bundle",
            "../refs",
            "--yes",
            "--skills",
            "none",
        ];
        let mut preview = init.to_vec();
        preview.push("--dry-run");
        run(&adopted, &preview, 0);
        assert!(!adopted.join("design-system").exists());
        put(&adopted, "design-system/sources/theme.css", "owner");
        assert!(run(&adopted, &init, 1).contains("conflict"));
        assert!(!adopted.join(".broccoli/install.json").exists());
        fs::remove_file(adopted.join("design-system/sources/theme.css")).unwrap();
        run(&adopted, &init, 0);
        run(&adopted, &["update"], 0);
        assert_eq!(read(&adopted, "DESIGN.md"), "Owner decisions");
        for file in fs::read_dir(root.join("refs")).unwrap() {
            let file = file.unwrap();
            let name = file.file_name();
            for target in [root.join("portrait"), adopted.clone()] {
                assert_eq!(
                    fs::read(file.path()).unwrap(),
                    fs::read(target.join("design-system/sources").join(&name)).unwrap()
                );
            }
        }
    }

    fn starter() -> tempfile::TempDir {
        let dir = tempdir().unwrap();
        run(
            dir.path(),
            &["generator", "create", "sample", "--no-engine"],
            0,
        );
        dir
    }

    #[test]
    fn design_module() {
        let tmp = starter();
        let web = tmp.path().join("sample/apps/web/src");
        let exports = read(&web, "design-system/index.ts");
        for name in [
            "Button",
            "TextField",
            "Section",
            "StudioLayout",
            "Workspace",
            "CatalogPage",
        ] {
            assert!(exports.contains(name), "{name}");
        }
        assert!(read(&web, "main.tsx").contains("from \"@/design-system\""));
        assert!(!read(&web, "main.tsx").contains("components/ui"));
        assert!(read(&web, "design-system/system.css").contains("dusk"));
    }

    #[test]
    fn design_catalog() {
        let tmp = starter();
        let web = tmp.path().join("sample/apps/web/src");
        let sample = read(&web, "design-system/catalog/workspace-example.tsx");
        assert!(sample.contains("focus()") && sample.contains("role=\"status\""));
        assert!(read(&web, "design-system/catalog/catalog-page.tsx").contains("WorkspaceExample"));
        assert!(read(tmp.path(), "sample/e2e/design.spec.ts").contains("Design catalog"));
    }

    #[test]
    fn motion_storytelling() {
        let tmp = starter();
        let web = tmp.path().join("sample/apps/web/src");
        let css = read(&web, "design-system/system.css");
        assert!(css.contains("prefers-reduced-motion") && css.contains("data-arrival"));
        assert!(
            read(&web, "design-system/catalog/workspace-example.tsx").contains("Replay transition")
        );
        assert!(read(tmp.path(), "sample/e2e/design.spec.ts").contains("reducedMotion"));
    }

    #[test]
    fn design_boundaries() {
        let tmp = starter();
        let web = tmp.path().join("sample/apps/web");
        assert!(
            json_file(&web, "package.json")["scripts"]["check"]
                .as_str()
                .unwrap()
                .contains("design-boundaries.mjs")
        );
        assert!(web.join("design-boundaries.mjs").is_file());
        assert_eq!(
            json_file(&web, "design-boundaries.json")["roots"],
            json!(["src"])
        );
    }

    #[test]
    fn visual_composition() {
        assert_eq!(
            js(
                r#"
            const {composition}=await import('./.agents/scripts/design-review.mjs');
            const plan={alternatives:['Side inspector','Stacked form'],items:[
                {fact:'Add scene',owner:'Composer',narrow:'Below outline',wide:'Next to outline',change:'stay',primary:true},
                {fact:'Status',owner:'Row',narrow:'Wrap',wide:'Inline',change:'merge'}]};
            const results=[composition(plan).owners];
            for(const extra of [{...plan.items[0],primary:false},{...plan.items[0],fact:'Second action'}]){
                try{composition({...plan,items:[...plan.items,extra]})}catch{results.push('blocked')}
            }
            return results;
        "#,
                V::Null
            ),
            json!([2, "blocked", "blocked"])
        );
    }

    #[test]
    fn design_review_cases() {
        assert_eq!(
            js(
                r#"
            const {score}=await import('./.agents/scripts/design-review.mjs');
            const key=[{id:'one',defects:['duplicate','clipped']},{id:'two',defects:[]}];
            const findings=key.map(row=>({...row,annotation:'Checked scene outline'}));
            const good=score(key,findings);
            findings[0].defects=['duplicate'];findings[1].defects=['clipped'];
            return [good.pass,score(key,findings)];
        "#,
                V::Null
            ),
            json!([true,{"confirmed":1,"misses":1,"falseRejections":1,"pass":false}])
        );
    }

    #[test]
    fn unaided_journeys() {
        assert_eq!(
            js(
                r#"
            const {journey}=await import('./.agents/scripts/design-review.mjs');
            const row={goal:'Add a scene',outcome:'New title visible',evaluator:'Independent',fixture:'Sample',revision:'abc123',steps:['Find editor','Submit'],wrongTurns:[],hints:[],completed:true,recovery:'Correct empty title'};
            const result=[journey(row).pass,journey({...row,hints:['Use editor']}).pass,journey({...row,completed:false}).pass];
            try { journey({...row,wrongTurns:['Lost in settings']}); } catch { result.push('needs regression'); }
            return result;
        "#,
                V::Null
            ),
            json!([true, false, false, "needs regression"])
        );
    }
}
