import type { Metadata } from "next";
import "./globals.css";
import { AuthProvider } from "@/lib/auth-provider";
import { Nav } from "@/components/nav";
import { RouteGuard } from "@/components/route-guard";
import { SessionRefresh } from "@/components/session-refresh";

export const metadata: Metadata = {
  title: "FluxaPay Merchant Dashboard",
  description: "Authenticated payment management for FluxaPay merchants",
};

const themeInitScript = `
(function () {
  try {
    var stored = localStorage.getItem('theme');
    var prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
    var dark = stored ? stored === 'dark' : prefersDark;
    document.documentElement.classList.toggle('dark', dark);
  } catch (e) {}
})();
`;

export default function RootLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <html lang="en" suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: themeInitScript }} />
      </head>
      <body className="min-h-screen bg-slate-50 text-slate-900 antialiased dark:bg-slate-950 dark:text-slate-100">
        <SessionRefresh />
        <AuthProvider>
          <RouteGuard>
            <Nav />
            {children}
          </RouteGuard>
        </AuthProvider>
      </body>
    </html>
  );
}
