# Product agent experience

The conversation is a common entry point for asking, planning, creating, and delegating work. Keep direct product actions available. Start with the current object and one useful outcome. Add advanced controls when the product supports the corresponding capability. The runtime, policy, and persistence requirements are defined in the [product agent standard](product-agents.md).

## Surfaces

| Surface | Use |
| --- | --- |
| Sidebar | Ask about the current article, task, or selection alongside existing work. Show the referenced object visibly. |
| Fullscreen | Research a topic, review a conversation history, or manage longer runs. |
| Split view | Keep the conversation and result visible while reviewing or editing the result. On narrow screens, switch between them with named controls. |

Preserve the conversation, draft, explicit context, and active run when changing the layout. If the current product object changes, keep explicit references stable and show the new implicit context before the next send. Give each surface a conversation title and a way to start or switch conversations. Show the conversation, pending approval or results, and composer in reading order. Expose details such as usage, sources, and run events on demand.

## Composer

An example sidebar at the approval step is shown below. Reading order follows the conversation. The proposal stays separate from the message field so that sending a clarification cannot approve the change.

```text
Equipment review                         Expand   New   More

You       What do I need to do next? Draft a task.
Agent     Review the equipment list by Friday.
          Source   Production notes · v3 · paragraph 2

          Task proposal                         Awaiting approval
          Title    Review the equipment list
          List     My tasks
          Due      No date set                       Choose date
          Edit             Dismiss                   Create task

Context   Production notes ×                     Manage sources
          Ask a question or add a clarification
Add       @ Mention    / Skills    Auto mode    Dictate    Send
```

Use one labeled, multiline message field. Keep sending, active context, and the current work mode easy to find. Show optional controls when the product supports them.

| Control | Behavior |
| --- | --- |
| **Add** | Pick files, images, or authorized integrations and tools. Show upload progress, errors, removals, and restrictions before sending. Where supported, allow drag and drop, paste, and screenshots with equivalent keyboard actions. |
| **Mention** (`@`) | Search accessible objects, sources, and agents. Show a label, type, and scope for each choice. Keep chosen items inspectable and removable. Treat an agent mention as a choice of role within existing authority. |
| **Skills and commands** (`/`) | Discover supported procedures and quick scenarios with a short description and expected result. Show selected skills in the composer and apply the usual operation policy. |
| **Model and effort** | Default to automatic routing where configured. Offer approved model and reasoning-effort choices where appropriate. Put provider, limits, and per-run usage in details. Describe a provider change before it affects the applicable data or approval. |
| **Work mode and authority** | Show the active work mode and make operation permissions inspectable. Changing the work mode keeps the established authority. |
| **Microphone and voice** | Label dictation and live voice separately. Indicate microphone use, permission, and recording status. |
| **Send** | Make sending explicit. When queueing or scheduling is available, show whether the request will start now, wait its turn, or start later. Preserve a failed draft and announce the recovery action. |

Support keyboard selection in autocomplete, close popups with Escape, and keep text editing available when a suggestion is unavailable. Reserve an unambiguous way to insert newlines. Respect input-method composition before dispatch. Persist drafts where the product's retention policy permits it.

## Work modes and authority

| Work mode | Expected outcome |
| --- | --- |
| Auto | Choose a suitable supported way to handle the request. Show what the run is doing. |
| Ask | Give an explanation, recommendation, or cited answer. |
| Plan | Investigate and propose steps for review. |
| Agent | Carry out allowed operations and surface approvals when required. |
| Research | Gather evidence from authorized sources, compare findings, and explain uncertainty. |
| Create | Draft or revise a result such as a document, table, or visualization. |

Use Auto as the default work mode where supported. Voice is a channel available for supported modes. The product applies a separate authority policy to each operation. **Read only** permits retrieval and analysis. **Suggest** permits drafting proposals for review. **Confirm** requires approval for covered operations. **Auto** authority covers preauthorized operations within the stated policy. The two uses of Auto refer to different settings. For example, Auto work mode can select the article-to-task scenario while task creation still requires confirmation.

Before requesting confirmation, name the operation, target, material inputs, and expected effect. Use an action label such as **Create task**. Let the user edit or dismiss the proposal. Show a stale or revoked approval as a distinct state and provide the next safe action. Keep disabled operations discoverable only where their reason or recovery helps the user.

## Context and memory

Show what the agent can use now and what it used for a result. Label the open object or selection, attached files, prior messages, linked conversations, knowledge-base items, connected services, Web results, memory, and prior outcomes when available. Let users add, exclude, or pin sources they can access. Open citations at the relevant authorized version or explain that the source has changed or been removed. For long conversations, expose material summaries, decisions, or truncation when relevant to the next request. Show context usage where available and explain which material may be dropped.

If the product saves memory, distinguish run context, conversation history, project knowledge, and persistent personal preferences. Show scope, source, and who can use a saved item. Provide inspection, correction, deletion, and a way to turn saving off. Before a temporary conversation starts, describe what will be retained, for how long, and whether the product keeps an operation audit or created objects. Surface deletion and revocation across panels with the same status.

## Conversation history

Give saved conversations a readable automatic title that the user can rename. Reopen them at the latest meaningful state. Introduce full-text and semantic search, grouping by project or folder, pinning, and archive controls as history grows. Apply access and deletion rules to both text and vector indexes. Distinguish archiving, deleting, and sharing in the UI.

If editing, regenerating, comparing models, or branching is supported, show the branch point and selected version. An updated answer or branch follows the same approval flow for a new operation. Already committed outcomes stay visible as events in their originating branch. When starting a new conversation from existing work, preview transferred context and recheck access. Preview which messages, attachments, and artifact versions a share or export will include.

## Runs and approvals

Derive status from observable events. A run can show accepted, queued, collecting context, planning, executing, waiting for approval, checking, and completed when those steps apply. Show paused, failed, canceled, and expired distinctly. Summarize useful work such as **Read one article**, **Task proposal ready**, or **Task created**. Expand tool calls, sources, and errors with authorized details. Keep private model reasoning out of the transcript and progress panel. Display counts or percentages only when the total is known.

If the product offers a queue, show waiting order, dependencies where relevant, and which runs are active. Support adjusting priority, editing or removing queued input, and sequential or parallel execution where promised. Let users attach a clarification to a specific active run and confirm when it takes effect. Show whether a change needs a new run or approval. Pause, resume, and stop must describe which work can still be interrupted. Clearly show any already committed result and any available supported reversal.

Distinguish a disconnected browser from a failed run. Restore the actual status and results on reconnect. On transient failures, explain whether the system is retrying or the user can retry. Preserve the run or result identity when the same write is being recovered. If a result needs a new attempt, explain what the new attempt will do.

## Results and artifacts

Use formatted text and citations for answers. Show structured results in the appropriate product view. Link a created task from the transcript to the task itself. Where supported, use accessible tables, lists, figures, code previews, images, audio, video, downloadable files, documents, presentations, and forms. Provide a readable fallback for interactive content and label any action with side effects.

For editable artifacts, keep a product-owned object and version history. Open the object beside the conversation or in its native view. Let the user edit directly and send a selected fragment for revision with its object and version visible. Show the proposed changes and accept, compare, restore, save, or export when available. Handle concurrent edits and change of access explicitly. A restored revision records a new event. Download and export describe the selected version and target format.

## Voice and media

Offer dictation that produces an editable draft and a live voice channel where enabled. Show listening, transcribing, speaking, interrupted, and muted states. Let the user interrupt spoken output to correct the request. Stopping playback alone leaves a running operation unchanged. Provide pause, stop, and an immediate way back to text. Make transcript and playback controls accessible. Keep the conversation, task, and authority visible when switching channels.

Show camera or screen-sharing status, preview the capture area, and let the user stop capture from an available control. Declare how audio, video, and images are processed, transmitted, and retained. Recording, sending original media, and granting authority to act require the applicable user controls. Follow local media defaults and separate transfer consent. [Local media processing](decisions.md#adr-004-local-media-processing)

## Scheduled and proactive work

If background work is supported, make the run visible after leaving the conversation. For a one-time, recurring, or event-triggered run, preview the trigger, time zone, expected action, authority, limits, and delivery channel before activation. Show the next run or triggering condition, previous outcomes, and controls to pause, edit, or stop future runs. Show approval requests as waiting work.

For reminders, reports, and alerts, give the user control of sources, frequency, channels, and notification detail. Link delivery back to the authorized run or product result. Apply quiet hours, deduplication and opt-out. Keep sensitive content inside the application.

## Accessibility and acceptance

Start with the product's DESIGN.md. The starter web theme includes `leaf` and `paper`. Use the product's semantic tokens for text, focus, error, success, and surfaces, and verify contrast in every supported theme. Prefer native controls and the product's Base UI primitives for dialog, menu, and selection behavior. Use accessible names for icon buttons and associate errors with the relevant field. Make approval, progress, and failure recognizable without color or animation. Respect reduced motion. [Design system and verification](../.agents/CONTEXT.md#design-system)

Use the article-to-task path as an acceptance example. Open an article, ask for a recommendation and a task, inspect its citation, edit the proposal, and approve it. Simulate a lost response and reconnect to the same task. Repeat with permission revoked and observe a clear denial with no task created.

| Check | Expected observation |
| --- | --- |
| Keyboard | Reach composer, context, citation, proposal, approval, and result with visible focus. Menus and dialogs handle Escape and return focus to a useful control. Typing and selection remain possible while messages stream. |
| Announcements | Announce meaningful status changes and errors once in an appropriate live region. Keep streaming tokens and decorative motion out of repetitive announcements. |
| Responsive behavior | Verify narrow and wide layouts, zoom, long labels, touch targets, and reduced motion. The composer and active approval stay reachable when panes collapse. |
| Failure and retry | Distinguish connection, validation, permissions, and stale proposal states. Restore user text and focus. Replaying approval after a lost response recovers the original authorized outcome. |
| Optional capabilities | Verify memory settings, voice consent and stop, scheduling revocation, and artifact update conflicts when enabled. |

Use isolated browser tests for implemented surfaces. Record viewport, keyboard steps, fault injected, and observed result. Report screen reader findings separately when tested. [Accessibility checks](../.agents/skills/broccoli-better-accessibility/SKILL.md)
