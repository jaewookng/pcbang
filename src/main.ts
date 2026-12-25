import { mount } from 'svelte'
import './app.css'

// Browser habits that make no sense in an app.
addEventListener('contextmenu', (e) => e.preventDefault())
addEventListener('dragstart', (e) => e.preventDefault())
// An iPad pushes the page up to make room for its keyboard and may leave it there.
visualViewport?.addEventListener('resize', () => {
  if (visualViewport!.height > document.documentElement.clientHeight - 1) scrollTo(0, 0)
})

const { default: Screen } = location.pathname.startsWith('/seat') ? await import('./seat/Seat.svelte') : await import('./counter/Counter.svelte')
mount(Screen, { target: document.getElementById('app')! })
