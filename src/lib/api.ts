/** A refusal from the counter or from the guard. `code` has a translation under the same name in i18n. */
export class Problem extends Error {
  constructor(
    readonly code: string,
    readonly detail: Record<string, any> = {},
  ) {
    super(code)
  }
}

async function call(method: string, path: string, body?: unknown): Promise<any> {
  let response: Response
  try {
    response = await fetch(`/api/${path}`, {
      method,
      headers: body === undefined ? {} : { 'Content-Type': 'application/json' },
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
