/** A refusal from the server. `code` has a translation under the same name in i18n. */
export class Problem extends Error {
  constructor(
    readonly code: string,
    readonly detail: Record<string, any> = {},
  ) {
    super(code)
  }
}

/** With --demo, /seat?as=12 plays seat 12 without pairing. */
export const demoSeat = new URLSearchParams(location.search).get('as')

async function call(method: string, path: string, body?: unknown): Promise<any> {
  let response: Response
  try {
    response = await fetch(`/api/${path}`, {
      method,
      headers: { ...(body === undefined ? {} : { 'Content-Type': 'application/json' }), ...(demoSeat ? { 'X-Seat': demoSeat } : {}) },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch {
    throw new Problem('no_connection')
  }
  const answer = await response.json().catch(() => ({ error: 'no_connection' }))
  if (!response.ok) throw new Problem(answer.error ?? 'bad_request', answer)
  return answer
}

export const get = (path: string) => call('GET', path)
export const post = (path: string, body?: unknown) => call('POST', path, body)
