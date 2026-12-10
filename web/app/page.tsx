"use client"

import Link from "next/link"
import { Fragment } from "react"
import { motion, useReducedMotion } from "motion/react"
import { Button } from "@/components/ui/button"
import { Badge } from "@/components/ui/badge"
import {
  Card,
  CardHeader,
  CardTitle,
  CardDescription,
  CardContent,
} from "@/components/ui/card"
import { PaletteToggle } from "@/components/palette-toggle"
import { MobileNav } from "@/components/mobile-nav"
import { SiteHeader } from "@/components/site-header"
import { ThemeToggle } from "@/components/theme-toggle"
import { easeOut } from "@/lib/motion"
import { DASHBOARD_ROUTE, LANDING_LINKS } from "@/lib/navigation"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  FlashIcon,
  ArrowRight01Icon,
  DatabaseIcon,
  RadioIcon,
  CloudIcon,
  Wifi01Icon,
  SparklesIcon,
  ShieldCheckIcon,
  CheckmarkBadge01Icon,
  Pulse01Icon,
} from "@hugeicons/core-free-icons"

const heroHeadline = "Real-time infrastructure"
const heroAccent = "built for speed."

export default function LandingPage() {
  const reducedMotion = useReducedMotion()
  const enter = reducedMotion ? false : { opacity: 0, y: 14 }
  const shown = { opacity: 1, y: 0 }
  const transition = { duration: reducedMotion ? 0 : 0.48, ease: easeOut }

  const subsystems = [
    {
      title: "Rust Axum & Tokio Core",
      category: "Compute & Runtime",
      desc: "Multi-threaded asynchronous runtime delivering sub-millisecond p99 request routing with zero-panic reliability.",
      icon: FlashIcon,
      accent: "text-amber-500 dark:text-amber-400",
      gradient: "from-amber-500/20 via-amber-500/10 to-orange-500/5",
      borderGlow: "hover:border-amber-500/40",
      badge: "Axum 0.8",
    },
    {
      title: "PostgreSQL with SQLx",
      category: "Relational Storage",
      desc: "Robust relational persistence with asynchronous connection pooling, schema migrations, and strongly-typed queries.",
      icon: DatabaseIcon,
      accent: "text-blue-500 dark:text-blue-400",
      gradient: "from-blue-500/20 via-blue-500/10 to-cyan-500/5",
      borderGlow: "hover:border-blue-500/40",
      badge: "SQLx Pool",
    },
    {
      title: "Redis Cache & Streams",
      category: "In-Memory & Telemetry",
      desc: "Atomic key-value caching paired with append-only Redis Streams for distributed background worker consumer groups.",
      icon: Pulse01Icon,
      accent: "text-red-500 dark:text-red-400",
      gradient: "from-red-500/20 via-red-500/10 to-rose-500/5",
      borderGlow: "hover:border-red-500/40",
      badge: "Redis 7",
    },
    {
      title: "NATS JetStream Broker",
      category: "Distributed Pub/Sub",
      desc: "High-throughput asynchronous message broker enabling resilient inter-service event broadcasts and consumer streams.",
      icon: RadioIcon,
      accent: "text-emerald-500 dark:text-emerald-400",
      gradient: "from-emerald-500/20 via-emerald-500/10 to-teal-500/5",
      borderGlow: "hover:border-emerald-500/40",
      badge: "JetStream",
    },
    {
      title: "AWS S3 & MinIO Storage",
      category: "Object Storage",
      desc: "Cloud object storage bucket architecture with secure multipart uploads and time-limited presigned download URLs.",
      icon: CloudIcon,
      accent: "text-sky-500 dark:text-sky-400",
      gradient: "from-sky-500/20 via-sky-500/10 to-blue-500/5",
      borderGlow: "hover:border-sky-500/40",
      badge: "Presigned S3",
    },
    {
      title: "WebRTC Signaling Hub",
      category: "Real-Time P2P",
      desc: "Full-duplex WebSocket hub managing peer discovery, automatic SDP offers/answers, and live data channel exchange.",
      icon: Wifi01Icon,
      accent: "text-indigo-500 dark:text-indigo-400",
      gradient: "from-indigo-500/20 via-indigo-500/10 to-violet-500/5",
      borderGlow: "hover:border-indigo-500/40",
      badge: "WebSocket WS",
    },
    {
      title: "Multi-Model AI Agent",
      category: "Autonomous Intelligence",
      desc: "Unified AI completion studio integrating Google Gemini 1.5 and Anthropic Claude 3.5 with token execution telemetry.",
      icon: SparklesIcon,
      accent: "text-purple-500 dark:text-purple-400",
      gradient: "from-purple-500/20 via-purple-500/10 to-pink-500/5",
      borderGlow: "hover:border-purple-500/40",
      badge: "Multi-Model",
    },
    {
      title: "JWT Security & RBAC",
      category: "Authentication",
      desc: "Cryptographic Bearer token issuance with short-lived 15-minute expirations, bcrypt password hashing, and role checks.",
      icon: ShieldCheckIcon,
      accent: "text-emerald-500 dark:text-emerald-400",
      gradient: "from-emerald-500/20 via-emerald-500/10 to-green-500/5",
      borderGlow: "hover:border-emerald-500/40",
      badge: "HS256 Auth",
    },
  ]

  const metrics = [
    { value: "< 1.2ms", label: "p99 Internal Latency" },
    { value: "4 Subsystems", label: "PostgreSQL, Redis, NATS, S3" },
    { value: "100% Typed", label: "Rust + TypeScript + Zod" },
    { value: "Zero Crash", label: "AppError Global Boundaries" },
  ]

  return (
    <div className="relative isolate min-h-dvh">
      <div
        aria-hidden="true"
        className="ambient-backdrop bottom-auto h-[47rem]"
      />
      <SiteHeader
        navigation={
          <nav
            aria-label="Primary navigation"
            className="hidden items-center gap-6 text-sm font-medium text-muted-foreground lg:flex 3xl:gap-8"
          >
            {LANDING_LINKS.map(({ href, label }) => (
              <a
                key={href}
                href={href}
                className="rounded-md px-1 py-2 transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
              >
                {label}
              </a>
            ))}
          </nav>
        }
      >
        <PaletteToggle />
        <ThemeToggle />
        <Button
          asChild
          className="hidden h-10 gap-2 rounded-full px-4 lg:inline-flex"
        >
          <Link href={DASHBOARD_ROUTE}>
            Dashboard{" "}
            <HugeiconsIcon
              icon={ArrowRight01Icon}
              className="size-4"
              aria-hidden="true"
            />
          </Link>
        </Button>
        <MobileNav />
      </SiteHeader>

      <main id="main-content" tabIndex={-1} className="outline-none">
        <section className="py-[clamp(3rem,7vw,7rem)]">
          <div className="site-shell space-y-5 text-center sm:space-y-7">
            <motion.div
              initial={enter}
              animate={shown}
              transition={transition}
              className="inline-flex max-w-full flex-wrap items-center justify-center gap-x-2 gap-y-1 rounded-full border border-border/75 bg-card/80 px-4 py-2 text-xs font-medium text-muted-foreground shadow-xs backdrop-blur-md"
            >
              <span
                aria-hidden="true"
                className="size-2 shrink-0 rounded-full bg-emerald-600 dark:bg-emerald-400"
              />
              <span className="font-medium text-foreground">
                Distributed Cloud Stack
              </span>
              <span aria-hidden="true" className="text-muted-foreground">
                ·
              </span>
              <span>Tokio + Axum + Next.js</span>
            </motion.div>

            <h1
              aria-label={`${heroHeadline} ${heroAccent}`}
              className="mx-auto max-w-[22ch] text-[clamp(2.25rem,5.4vw,5rem)] leading-[1.06] font-bold tracking-[-0.045em] text-balance"
            >
              {heroHeadline.split(" ").map((word, index) => (
                <Fragment key={word}>
                  {index > 0 && " "}
                  <span
                    className="hero-word"
                    style={{ animationDelay: `${index * 55}ms` }}
                  >
                    {word}
                  </span>
                </Fragment>
              ))}{" "}
              <span className="block">
                {heroAccent.split(" ").map((word, index) => (
                  <Fragment key={word}>
                    {index > 0 && " "}
                    <span
                      className="hero-word text-theme-gradient"
                      style={{ animationDelay: `${110 + index * 55}ms` }}
                    >
                      {word}
                    </span>
                  </Fragment>
                ))}
              </span>
            </h1>

            <motion.p
              initial={enter}
              animate={shown}
              transition={{ ...transition, delay: reducedMotion ? 0 : 0.14 }}
              className="mx-auto max-w-[57ch] text-base leading-relaxed text-pretty text-muted-foreground sm:text-lg"
            >
              A production-ready full-stack engine built for sub-millisecond
              event streaming, relational persistence, distributed NATS pub/sub,
              object storage, and autonomous AI.
            </motion.p>

            <motion.div
              initial={enter}
              animate={shown}
              transition={{ ...transition, delay: reducedMotion ? 0 : 0.2 }}
              className="mx-auto flex w-full max-w-xs flex-col justify-center gap-3 pt-1 sm:max-w-none sm:flex-row"
            >
              <Button
                asChild
                size="lg"
                className="group min-h-11 gap-2.5 rounded-full px-6 shadow-sm motion-safe:hover:-translate-y-0.5"
              >
                <Link href={DASHBOARD_ROUTE}>
                  <span>Launch Live Dashboard</span>
                  <HugeiconsIcon
                    icon={ArrowRight01Icon}
                    className="size-4 motion-safe:transition-transform motion-safe:group-hover:translate-x-0.5"
                    aria-hidden="true"
                  />
                </Link>
              </Button>
              <Button
                asChild
                variant="outline"
                size="lg"
                className="min-h-11 rounded-full bg-card/75 px-6 backdrop-blur-sm"
              >
                <a href="#subsystems">Explore Subsystems</a>
              </Button>
            </motion.div>
          </div>
        </section>

        <section
          id="metrics"
          aria-label="Architecture metrics"
          className="site-shell pb-6 sm:pb-10"
        >
          <Card className="rounded-3xl bg-card/80 py-0 backdrop-blur-md">
            <div className="grid grid-cols-2 gap-2 p-3 sm:grid-cols-4 sm:gap-4 sm:p-5">
              {metrics.map((m, i) => (
                <motion.div
                  key={m.label}
                  initial={enter}
                  whileInView={shown}
                  viewport={{ once: true, amount: 0.15 }}
                  transition={{
                    ...transition,
                    delay: reducedMotion ? 0 : i * 0.055,
                  }}
                  className="flex min-w-0 flex-col items-center justify-center gap-2 rounded-2xl bg-muted/50 p-3 text-center sm:p-5"
                >
                  <div className="text-lg font-bold tracking-tight text-primary tabular-nums sm:text-2xl">
                    {m.value}
                  </div>
                  <div className="text-xs leading-snug text-muted-foreground sm:text-sm">
                    {m.label}
                  </div>
                </motion.div>
              ))}
            </div>
          </Card>
        </section>

        <section
          id="subsystems"
          className="border-b border-border/60 py-10 sm:py-16 lg:py-20"
        >
          <div className="site-shell space-y-6 sm:space-y-9">
            <div className="mx-auto max-w-[60ch] space-y-3 text-center">
              <Badge
                variant="outline"
                className="rounded-full border-primary/30 px-3 py-1 text-xs tracking-wider text-primary uppercase"
              >
                Modular Vertical Slices
              </Badge>
              <h2 className="text-2xl font-bold tracking-tight text-balance sm:text-4xl">
                Eight Unified Cloud Subsystems
              </h2>
              <p className="text-sm leading-relaxed text-pretty text-muted-foreground sm:text-base">
                Every subsystem operates as an isolated, self-contained vertical
                slice with dedicated routes, DTO contracts, and zero-panic error
                handling.
              </p>
            </div>

            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4 3xl:gap-6">
              {subsystems.map((sub, i) => (
                <motion.div
                  key={sub.title}
                  initial={enter}
                  whileInView={shown}
                  viewport={{ once: true, amount: 0.15 }}
                  transition={{
                    ...transition,
                    delay: reducedMotion ? 0 : (i % 4) * 0.055,
                  }}
                  whileHover={reducedMotion ? undefined : { y: -3 }}
                  className="min-w-0"
                >
                  <Card className={`h-full ${sub.borderGlow}`}>
                    <CardHeader>
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div
                          className={`flex size-11 items-center justify-center rounded-2xl bg-gradient-to-br ${sub.gradient} ${sub.accent} border border-border/55`}
                        >
                          <HugeiconsIcon icon={sub.icon} className="size-5" />
                        </div>
                        <Badge
                          variant="secondary"
                          className="rounded-full bg-muted/70 text-xs"
                        >
                          {sub.badge}
                        </Badge>
                      </div>
                      <CardTitle className="pt-2 text-base font-semibold">
                        {sub.title}
                      </CardTitle>
                      <div className="text-xs font-medium text-muted-foreground">
                        {sub.category}
                      </div>
                    </CardHeader>
                    <CardContent>
                      <CardDescription className="text-sm leading-relaxed text-muted-foreground">
                        {sub.desc}
                      </CardDescription>
                    </CardContent>
                  </Card>
                </motion.div>
              ))}
            </div>
          </div>
        </section>

        <section id="telemetry" className="site-shell py-10 sm:py-16 lg:py-20">
          <div className="relative isolate rounded-3xl border border-border/80 bg-card/80 p-5 shadow-sm sm:p-8 lg:p-10">
            <div aria-hidden="true" className="ambient-backdrop rounded-3xl" />

            <div className="grid grid-cols-1 items-center gap-6 lg:grid-cols-12 lg:gap-8">
              <div className="min-w-0 space-y-3 sm:space-y-4 lg:col-span-6">
                <div className="flex items-center gap-2">
                  <HugeiconsIcon
                    icon={CheckmarkBadge01Icon}
                    className="size-5 shrink-0 text-emerald-600 dark:text-emerald-400"
                  />
                  <span className="text-xs font-semibold tracking-wider text-primary uppercase">
                    Live Cluster Ready
                  </span>
                </div>
                <h2 className="text-2xl font-bold tracking-tight text-balance sm:text-3xl">
                  Monitor & Control Everything From One Workspace
                </h2>
                <p className="max-w-[54ch] text-sm leading-relaxed text-muted-foreground sm:text-base">
                  The dashboard provides real-time state synchronization for all
                  databases, message queues, file buckets, and WebSocket
                  channels with one-click demo data seeding.
                </p>
                <div className="pt-2">
                  <Button
                    asChild
                    size="lg"
                    className="min-h-11 max-w-full gap-2 rounded-full px-4 text-center whitespace-normal sm:px-5"
                  >
                    <Link href={DASHBOARD_ROUTE}>
                      <span>Open Operations Dashboard</span>
                      <HugeiconsIcon
                        icon={ArrowRight01Icon}
                        className="size-4"
                      />
                    </Link>
                  </Button>
                </div>
              </div>

              <div className="relative min-w-0 space-y-3 overflow-hidden rounded-2xl border border-border/80 bg-background/85 p-4 font-mono text-xs shadow-inner sm:p-5 lg:col-span-6">
                <div className="bg-theme-gradient absolute inset-x-0 top-0 h-[2px]" />
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border/50 pb-3 text-muted-foreground">
                  <span className="min-w-0 font-semibold wrap-anywhere text-foreground">
                    cluster.telemetry.stream
                  </span>
                  <span className="flex shrink-0 items-center gap-1.5 text-[10px] text-emerald-600 sm:text-xs dark:text-emerald-500">
                    <span className="size-2 rounded-full bg-emerald-600 motion-safe:animate-pulse dark:bg-emerald-500" />
                    HEALTHY
                  </span>
                </div>
                <div className="space-y-1.5 leading-relaxed wrap-anywhere text-muted-foreground">
                  <div>
                    <span className="font-semibold text-blue-600 dark:text-blue-400">
                      [postgres]
                    </span>{" "}
                    connection_pool: 10/10 active • latency: 0.4ms
                  </div>
                  <div>
                    <span className="font-semibold text-red-600 dark:text-red-400">
                      [redis]
                    </span>{" "}
                    memory: 28MB • streams: active • xread: synced
                  </div>
                  <div>
                    <span className="font-semibold text-emerald-600 dark:text-emerald-400">
                      [nats]
                    </span>{" "}
                    jetstream cluster operational • peers: 4
                  </div>
                  <div>
                    <span className="font-semibold text-amber-600 dark:text-amber-400">
                      [s3]
                    </span>{" "}
                    minio object storage bucket verified
                  </div>
                  <div>
                    <span className="font-semibold text-indigo-600 dark:text-indigo-400">
                      [webrtc]
                    </span>{" "}
                    ws://localhost:8080/ws/rtc signaling hub ok
                  </div>
                </div>
              </div>
            </div>
          </div>
        </section>
      </main>

      <footer className="border-t border-border/60 py-6 text-center text-xs text-muted-foreground sm:py-8">
        <div className="site-shell flex flex-col items-center justify-between gap-3 sm:flex-row">
          <span className="text-[11px] sm:text-xs">
            Production High-Performance Architecture • Rust Axum & Next.js
          </span>
          <div className="flex flex-wrap items-center justify-center gap-3 font-mono text-xs sm:gap-4">
            <Link
              href={DASHBOARD_ROUTE}
              className="transition-colors hover:text-foreground"
            >
              Dashboard
            </Link>
            <span>•</span>
            <a
              href="#subsystems"
              className="transition-colors hover:text-foreground"
            >
              Subsystems
            </a>
            <span>•</span>
            <a
              href="#metrics"
              className="transition-colors hover:text-foreground"
            >
              Metrics
            </a>
          </div>
        </div>
      </footer>
    </div>
  )
}
