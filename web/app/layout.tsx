import { Geist, Geist_Mono } from "next/font/google"
import type { Metadata } from "next"
import Script from "next/script"

import "./globals.css"
import { ThemeProvider } from "@/components/theme-provider"
import { TooltipProvider } from "@/components/ui/tooltip"
import { DEFAULT_GRADIENT, DEFAULT_PALETTE } from "@/lib/theme-defaults"
import { cn } from "@/lib/utils"

const geistSans = Geist({ subsets: ["latin"], variable: "--font-sans" })

const fontMono = Geist_Mono({
  subsets: ["latin"],
  variable: "--font-mono",
})

export const metadata: Metadata = {
  title: "Hackathon Core",
  description: "Real-time infrastructure and an operations dashboard for Hackathon Core.",
}

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode
}>) {
  return (
    <html
      lang="en"
      data-palette={DEFAULT_PALETTE}
      data-gradient={DEFAULT_GRADIENT}
      data-scroll-behavior="smooth"
      suppressHydrationWarning
      className={cn("antialiased", fontMono.variable, "font-sans", geistSans.variable)}
    >
      <body>
        <Script id="restore-palette" strategy="beforeInteractive">
          {`try {
            const saved = JSON.parse(localStorage.getItem("theme-storage") || "null");
            const theme = saved?.state ?? saved;
            if (theme?.palette) document.documentElement.dataset.palette = theme.palette;
            if (theme?.gradient) document.documentElement.dataset.gradient = theme.gradient;
          } catch {}`}
        </Script>
        <a href="#main-content" className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-60 focus:rounded-lg focus:bg-primary focus:px-4 focus:py-2 focus:text-primary-foreground">
          Skip to main content
        </a>
        <ThemeProvider>
          <TooltipProvider delayDuration={200}>{children}</TooltipProvider>
        </ThemeProvider>
      </body>
    </html>
  )
}
