## Why

An agent checking a local interface can select the user's open Chrome and interrupt their work. Define a shared rule for choosing browser sessions.

## What Changes

- Use headless Chromium for routine checks and a separate window for demos.
- Require an explicit task-specific request before accessing the user's Chrome.
- Isolate sessions across agents and explain test sign-in.

## Impact

Apply the rules in BroccoliHarness and new projects. Existing repositories, browser configuration, and global tools are outside scope.
