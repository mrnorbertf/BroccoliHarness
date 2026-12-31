# Broccoli project guidance

Apply the current project rules and approved scope. Read the original SKILL.md and the references relevant to the task. Treat upstream installation, execution, publication and credentials as optional capabilities that require explicit authorization.

# React Native skills

Record a `nativePlan` for gestures, safe areas, keyboard avoidance, platform back navigation and screen reader behavior. Prefer platform navigation, Pressable with accessible labels and native text components. Keep list keys stable, virtualize long lists, avoid expensive row rerenders and size images before display.

Use transform and opacity for motion with a reduced-motion fallback. Test text scaling, touch targets, focus after navigation and gesture cancellation in a simulator or on a device. Compare scroll responsiveness in a release build. Identify device, OS, build and actual outcome, including a failed action and recovery. Browser previews cannot certify native behavior. Block delivery when the native evidence path is unavailable.


License and attribution are retained in the [source notice](../../licenses/vercel-labs.md).

[Original entry](https://github.com/vercel-labs/agent-skills/blob/18e8440f8e9eebe072fe1617bf19af957e942a97/skills/react-native-skills/SKILL.md)
