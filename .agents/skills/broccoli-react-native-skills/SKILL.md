---
name: broccoli-react-native-skills
description: Design and inspect React Native and Expo interaction on a device.
license: MIT
metadata:
  parent: vercel-react-native-skills
---

# React Native skills

Record a `nativePlan` for gestures, safe areas, keyboard avoidance, platform back navigation and screen reader behavior. Prefer platform navigation, Pressable with accessible labels and native text components. Keep list keys stable, virtualize long lists, avoid expensive row rerenders and size images before display.

Use transform and opacity for motion with a reduced-motion fallback. Test text scaling, touch targets, focus after navigation and gesture cancellation in a simulator or on a device. Compare scroll responsiveness in a release build. Identify device, OS, build and actual outcome, including a failed action and recovery. Browser previews cannot certify native behavior. Block delivery when the native evidence path is unavailable.

## Provenance

Adapted for Broccoli from [vercel-react-native-skills](https://github.com/vercel-labs/agent-skills/blob/18e8440f8e9eebe072fe1617bf19af957e942a97/skills/react-native-skills/SKILL.md) · [MIT](../../licenses/vercel-labs.md).
