import { describe, it, expect } from "bun:test"
import { isThemeShortcut } from "../components/theme-provider"
import { useThemeStore } from "../lib/theme-store"
import { setPalette, setGradient, PALETTES, GRADIENTS } from "../hooks/use-palette"

describe("Zustand Theme Store & Persistence", () => {
  it("defaults to Deep Carbon and Cosmic Nebula", () => {
    const state = useThemeStore.getState()
    expect(state.palette).toBe("carbon")
    expect(state.gradient).toBe("nebula")
  })

  it("lists the defaults first and keeps all existing theme choices", () => {
    expect(PALETTES.map((p) => p.id)).toEqual(["carbon", "aurora", "graphite", "obsidian"])
    expect(GRADIENTS.map((g) => g.id)).toEqual(["nebula", "sunset", "violet", "aurora"])
  })

  it("updates palette and gradient state in Zustand store cleanly", () => {
    setPalette("aurora")
    expect(useThemeStore.getState().palette).toBe("aurora")

    setGradient("sunset")
    expect(useThemeStore.getState().gradient).toBe("sunset")

    setPalette("carbon")
    setGradient("nebula")
    expect(useThemeStore.getState().palette).toBe("carbon")
    expect(useThemeStore.getState().gradient).toBe("nebula")
  })
})

describe("Theme shortcut", () => {
  it("ignores keydown events without a key", () => {
    expect(isThemeShortcut(new Event("keydown"))).toBe(false)
  })

  it("toggles on plain D and leaves composition and modified shortcuts alone", () => {
    const keydown = (properties: Partial<KeyboardEvent>) =>
      Object.assign(new Event("keydown", { cancelable: true }), properties)

    expect(isThemeShortcut(keydown({ key: "d" }))).toBe(true)
    expect(isThemeShortcut(keydown({ key: "D", shiftKey: true }))).toBe(true)
    expect(isThemeShortcut(keydown({ key: "End" }))).toBe(false)
    expect(isThemeShortcut(keydown({ key: "d", ctrlKey: true }))).toBe(false)
    expect(isThemeShortcut(keydown({ key: "d", repeat: true }))).toBe(false)
    expect(isThemeShortcut(keydown({ key: "d", isComposing: true }))).toBe(false)

    const handled = keydown({ key: "d" })
    handled.preventDefault()
    expect(isThemeShortcut(handled)).toBe(false)
  })
})
