import { describe, it, expect } from "bun:test"
import { renderToStaticMarkup } from "react-dom/server"
import LandingPage from "../app/page"
import AuditCatalogPage from "../app/telemetry/dashboard/audit-logs/page"
import { generateStaticParams as auditTypeParams } from "../app/telemetry/dashboard/audit-logs/[type]/page"
import { SiteHeader } from "../components/site-header"
import {
  QUICK_ROUTES,
  REQUEST_TYPES,
  auditRequestRoute,
} from "../features/audit-logs/request-types"
import {
  AUDIT_LOGS_ROUTE,
  DASHBOARD_ROUTE,
  LANDING_LINKS,
  WORKSPACE_VIEWS,
  isWorkspaceView,
} from "../lib/navigation"

describe("Mobile Navigation Configuration & Routes", () => {
  it("shares the landing anchors and audit route between navigation layouts", () => {
    expect(LANDING_LINKS.map((link) => link.href)).toEqual([
      "#subsystems",
      "#metrics",
      "#telemetry",
    ])
    expect(AUDIT_LOGS_ROUTE.startsWith(`${DASHBOARD_ROUTE}/`)).toBe(true)
    expect(DASHBOARD_ROUTE).toBe("/telemetry/dashboard")
  })

  it("accepts the four workspace tabs and rejects unknown values", () => {
    expect(WORKSPACE_VIEWS.map((view) => view.id)).toEqual([
      "all",
      "data",
      "realtime",
      "ai",
    ])
    expect(WORKSPACE_VIEWS.every((view) => isWorkspaceView(view.id))).toBe(true)
    expect(isWorkspaceView("audit-logs")).toBe(false)
    expect(isWorkspaceView("")).toBe(false)
    expect(WORKSPACE_VIEWS.map(({ href }) => href)).toEqual([
      DASHBOARD_ROUTE,
      `${DASHBOARD_ROUTE}/data`,
      `${DASHBOARD_ROUTE}/realtime`,
      `${DASHBOARD_ROUTE}/ai`,
    ])
  })

  it("renders a request-type catalog with a dedicated route for each group", () => {
    const html = renderToStaticMarkup(<AuditCatalogPage />)
    expect(html).toContain('aria-label="Request types"')
    expect(html).not.toContain("Unlock audit logs")
    expect(html).not.toContain("Recorded requests")
    for (const type of REQUEST_TYPES) {
      expect(html).toContain(`href="${auditRequestRoute(type.id)}"`)
    }
    expect(html).toContain(`href="${auditRequestRoute("all")}"`)
    expect(html).toContain(`href="${auditRequestRoute("decide")}"`)
    expect(QUICK_ROUTES.some((route) => route.path === "/decide")).toBe(true)
    expect(auditTypeParams().map(({ type }) => type)).toEqual([
      "all",
      ...REQUEST_TYPES.map(({ id }) => id),
    ])
  })

  it("renders a named home link and the page's navigation actions from the server", () => {
    const html = renderToStaticMarkup(
      <SiteHeader
        navigation={<nav aria-label="Primary navigation">Sections</nav>}
      >
        <button type="button" aria-label="Open navigation menu" />
      </SiteHeader>
    )
    expect(html).toContain('aria-label="Hackathon Core home"')
    expect(html).toContain('href="/"')
    expect(html).toContain('aria-label="Primary navigation"')
    expect(html).toContain('aria-label="Open navigation menu"')
  })

  it("keeps the animated headline readable as a single accessible heading", () => {
    const html = renderToStaticMarkup(<LandingPage />)
    expect(html).toContain(
      '<h1 aria-label="Real-time infrastructure built for speed."'
    )
  })
})
