"use client"

import { useSyncExternalStore } from "react"
import { usePalette, PALETTES, GRADIENTS } from "@/hooks/use-palette"
import { Button } from "@/components/ui/button"
import { DEFAULT_GRADIENT } from "@/lib/theme-defaults"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { HugeiconsIcon } from "@hugeicons/react"
import { PaintBoardIcon, Tick02Icon, SparklesIcon } from "@hugeicons/core-free-icons"

export function PaletteToggle() {
  const { palette, setPalette, gradient, setGradient } = usePalette()
  const mounted = useSyncExternalStore(
    () => () => {},
    () => true,
    () => false
  )

  const currentGradient = GRADIENTS.find((g) => g.id === (mounted ? gradient : DEFAULT_GRADIENT)) || GRADIENTS[0]

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="outline"
          size="sm"
          className="size-11 gap-2 rounded-full px-0 font-medium text-muted-foreground hover:text-foreground lg:h-10 lg:w-auto lg:px-3.5"
          aria-label="Customize palette and gradient"
          title="Customize palette and gradient"
          disabled={!mounted}
        >
          <HugeiconsIcon icon={PaintBoardIcon} className="size-4" aria-hidden="true" />
          <span className="hidden text-xs lg:inline">{currentGradient.name}</span>
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" collisionPadding={12} className="w-60 max-w-[calc(100vw-1.5rem)] rounded-2xl border border-border/65 p-1.5">
        <DropdownMenuLabel className="flex items-center gap-1.5 text-[11px] font-mono uppercase tracking-wider text-muted-foreground">
          <HugeiconsIcon icon={SparklesIcon} className="size-3 text-primary" />
          <span>Gradient Theme</span>
        </DropdownMenuLabel>
        <DropdownMenuSeparator />
        {GRADIENTS.map((g) => (
          <DropdownMenuItem
            key={g.id}
            onClick={() => setGradient(g.id)}
            className="flex min-h-10 items-center justify-between rounded-xl px-2.5 py-1.5 text-sm"
          >
            <div className="flex items-center gap-2.5">
              <span className={`size-3 rounded-full shrink-0 ${g.dot}`} />
              <div className="flex flex-col">
                <span className="font-medium text-foreground">{g.name}</span>
                <span className="text-xs text-muted-foreground">{g.desc}</span>
              </div>
            </div>
            {gradient === g.id && (
              <HugeiconsIcon icon={Tick02Icon} className="size-3.5 text-primary shrink-0" />
            )}
          </DropdownMenuItem>
        ))}

        <DropdownMenuSeparator />
        <DropdownMenuLabel className="text-[11px] font-mono uppercase tracking-wider text-muted-foreground">
          Background Depth
        </DropdownMenuLabel>
        <DropdownMenuSeparator />
        {PALETTES.map((p) => (
          <DropdownMenuItem
            key={p.id}
            onClick={() => setPalette(p.id)}
            className="flex min-h-10 items-center justify-between rounded-xl px-2.5 py-1.5 text-sm"
          >
            <div className="flex items-center gap-2.5">
              <span className={`size-2.5 rounded-full shrink-0 ${p.dot}`} />
              <div className="flex flex-col">
                <span className="font-medium text-foreground">{p.name}</span>
              </div>
            </div>
            {palette === p.id && (
              <HugeiconsIcon icon={Tick02Icon} className="size-3.5 text-primary shrink-0" />
            )}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
