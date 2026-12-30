import {
  DocsMenu,
  DocsPager,
  DocsSectionLabel,
  DocsSidebar,
} from "@/components/docs-nav";
import { DocsToc } from "@/components/docs-toc";
import { SiteFooter } from "@/components/site-footer";
import { SiteHeader } from "@/components/site-header";

export default function DocsLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <>
      <SiteHeader />
      <div className="mx-auto grid max-w-7xl gap-12 px-5 lg:grid-cols-[13rem_minmax(0,1fr)] xl:grid-cols-[13rem_minmax(0,1fr)_13rem]">
        <aside className="hidden lg:block">
          <div className="sticky top-16 max-h-[calc(100vh-4rem)] overflow-y-auto py-12">
            <DocsSidebar />
          </div>
        </aside>
        <main className="min-w-0 py-8 lg:py-12">
          <DocsMenu />
          <DocsSectionLabel />
          <article className="prose prose-invert max-w-none">{children}</article>
          <DocsPager />
        </main>
        <aside className="hidden xl:block">
          <div className="sticky top-16 max-h-[calc(100vh-4rem)] overflow-y-auto py-12">
            <DocsToc />
          </div>
        </aside>
      </div>
      <SiteFooter />
    </>
  );
}
