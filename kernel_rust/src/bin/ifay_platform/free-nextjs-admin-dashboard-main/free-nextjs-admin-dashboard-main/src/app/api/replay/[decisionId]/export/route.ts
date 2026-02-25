import { NextResponse } from "next/server";

const apiBase =
  process.env.IFAY_API_BASE_URL ||
  process.env.NEXT_PUBLIC_IFAY_API_BASE_URL ||
  "http://127.0.0.1:8090";

export async function GET(
  request: Request,
  { params }: { params: Promise<{ decisionId: string }> },
) {
  try {
    const { decisionId } = await params;
    const { searchParams } = new URL(request.url);
    const query = searchParams.toString();
    const upstream = await fetch(
      `${apiBase}/replay/${encodeURIComponent(decisionId)}/export${query ? `?${query}` : ""}`,
      { cache: "no-store" },
    );

    const data = await upstream.json().catch(() => null);
    if (!upstream.ok) {
      const errorMessage =
        typeof data === "object" && data && "error" in data
          ? String((data as { error: string }).error)
          : `Export failed: ${upstream.status}`;
      return NextResponse.json({ error: errorMessage }, { status: upstream.status });
    }

    return NextResponse.json(data, { status: 200 });
  } catch (error) {
    return NextResponse.json(
      {
        error:
          error instanceof Error
            ? error.message
            : "Failed to proxy export request",
      },
      { status: 500 },
    );
  }
}
