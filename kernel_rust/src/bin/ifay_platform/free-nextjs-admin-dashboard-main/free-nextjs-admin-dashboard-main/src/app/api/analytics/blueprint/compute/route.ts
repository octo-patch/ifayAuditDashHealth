import { NextResponse } from "next/server";

const apiBase =
  process.env.IFAY_API_BASE_URL ||
  process.env.NEXT_PUBLIC_IFAY_API_BASE_URL ||
  "http://127.0.0.1:8090";

export async function POST(request: Request) {
  try {
    const body = await request.json();
    const upstream = await fetch(`${apiBase}/analytics/blueprint/compute`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body),
      cache: "no-store",
    });

    const data = await upstream.json().catch(() => null);
    if (!upstream.ok) {
      const errorMessage =
        typeof data === "object" && data && "error" in data
          ? String((data as { error: string }).error)
          : `Compute failed: ${upstream.status}`;
      return NextResponse.json({ error: errorMessage }, { status: upstream.status });
    }

    return NextResponse.json(data, { status: 200 });
  } catch (error) {
    return NextResponse.json(
      {
        error:
          error instanceof Error
            ? error.message
            : "Failed to proxy analytics blueprint compute request",
      },
      { status: 500 },
    );
  }
}
