import type { ReactNode } from "react"
import Link from "next/link"
import { HugeiconsIcon } from "@hugeicons/react"
import { FlashIcon } from "@hugeicons/core-free-icons"

export function SiteHeader({
  navigation,
  children,
}: {
  navigation?: ReactNode
  children: ReactNode
}) {
  return (
    <header className="pointer-events-none sticky top-0 z-40">
      <div className="site-shell py-2 sm:py-3">
        <div className="pointer-events-auto flex min-h-14 min-w-0 items-center justify-between gap-2 rounded-full border border-border/80 bg-background/90 py-1.5 pr-1.5 pl-3 shadow-sm backdrop-blur-xl sm:min-h-16 sm:px-5">
          <Link
            href="/"
            className="flex min-w-0 items-center gap-2 rounded-full font-semibold tracking-tight outline-none focus-visible:ring-2 focus-visible:ring-ring"
            aria-label="Hackathon Core home"
          >
            <span className="hidden size-8 shrink-0 place-items-center rounded-xl bg-primary/12 text-primary min-[360px]:grid sm:size-9">
              <HugeiconsIcon
                icon={FlashIcon}
                className="size-4 sm:size-5"
                aria-hidden="true"
              />
            </span>
            <span className="truncate text-sm sm:text-base">
              Hackathon Core
            </span>
          </Link>
          {navigation}
          <div className="flex shrink-0 items-center gap-1 sm:gap-2">
            {children}
          </div>
        </div>
      </div>
    </header>
  )
}
