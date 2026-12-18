import { Request, Response, NextFunction } from "express";

/**
 * Issue #838: Reject mutation requests that are not JSON.
 *
 * Browser CORS-exempt form POSTs use `application/x-www-form-urlencoded` (or
 * multipart) and would otherwise bypass preflight. Requiring
 * `Content-Type: application/json` for POST/PUT/PATCH closes that CSRF vector.
 */
export function requireJsonContentType(
  req: Request,
  res: Response,
  next: NextFunction,
): void {
  if (["POST", "PUT", "PATCH"].includes(req.method)) {
    // Use Express's content-type negotiation so media type parameters
    // (e.g. charset=utf-8) are accepted.
    const contentType = req.headers["content-type"] ?? "";
    const isJson =
      req.is("application/json") === "application/json" ||
      contentType.toLowerCase().startsWith("application/json");
    if (!isJson) {
      res.status(415).json({ error: "Unsupported Media Type" });
      return;
    }
  }
  next();
}
