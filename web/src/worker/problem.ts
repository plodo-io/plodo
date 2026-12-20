/** RFC 7807 bodies as the .NET API writes them (plan section 1.4). */

const JSON_HEADERS = { "content-type": "application/problem+json; charset=utf-8" };

export function traceId(): string {
  const b = crypto.getRandomValues(new Uint8Array(16));
  const h = [...b].map((x) => x.toString(16).padStart(2, "0")).join("");
  return `00-${h}-${h.slice(0, 16)}-00`;
}

/** The `ErrorController` shape: `type` is null and present. */
export function problem(status: number, title: string, detail?: string, extra?: HeadersInit): Response {
  return new Response(JSON.stringify({ type: null, title, status, detail: detail ?? null, instance: traceId() }), {
    status,
    headers: { ...JSON_HEADERS, ...Object.fromEntries(new Headers(extra)) },
  });
}

/** ASP.NET's `ValidationProblemDetails`: `errors` keyed by the camelCase field name. */
export function validationProblem(field: string, message: string): Response {
  return new Response(
    JSON.stringify({
      type: "https://tools.ietf.org/html/rfc9110#section-15.5.1",
      title: "One or more validation errors occurred.",
      status: 400,
      errors: { [field]: [message] },
      traceId: traceId(),
    }),
    { status: 400, headers: JSON_HEADERS },
  );
}

export const NOT_PERMITTED = "You do not have permission for this session.";
export const SESSION_NOT_FOUND = "Session could not be found.";
export const RESOURCE_NOT_FOUND = "The requested resource was not found.";
export const SERVER_ERROR = "An error occured on our side. Please try again.";

export const forbiddenForSession = () => problem(401, NOT_PERMITTED);
