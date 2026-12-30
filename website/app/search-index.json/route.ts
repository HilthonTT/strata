import { searchIndex } from "@/lib/search-index";

// Written to a plain file by the static export.
export const dynamic = "force-static";

export async function GET() {
  return Response.json(await searchIndex());
}
