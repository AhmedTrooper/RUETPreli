import type { ReactNode } from "react"

export function DashboardHeading({
  section,
  title,
  description,
  children,
}: {
  section: ReactNode
  title: string
  description: string
  children?: ReactNode
}) {
  return (
    <div className="flex flex-wrap items-end justify-between gap-4 rounded-3xl border border-border/80 bg-card/80 p-5 shadow-xs sm:p-7">
      <div className="min-w-0 space-y-2">
        <div className="text-xs font-semibold tracking-widest text-primary uppercase">
          {section}
        </div>
        <h1 className="text-3xl font-bold tracking-tight text-balance sm:text-4xl">
          {title}
        </h1>
        <p className="max-w-[58ch] text-sm text-muted-foreground sm:text-base">
          {description}
        </p>
      </div>
      {children}
    </div>
  )
}
