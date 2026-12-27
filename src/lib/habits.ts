// Browser habits that make no sense in an app.
addEventListener('contextmenu', (e) => (e.target as Element).closest('input, textarea, a, code') || e.preventDefault())
addEventListener('dragstart', (e) => e.preventDefault())
// An iPad pushes the page up to make room for its keyboard and may leave it there.
visualViewport?.addEventListener('resize', () => {
  if (visualViewport!.height > document.documentElement.clientHeight - 1) scrollTo(0, 0)
})
