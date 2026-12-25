import { mount } from 'svelte'
import './app.css'
import { inShell, shell } from './lib/shell'

// Browser habits that make no sense on a kiosk.
addEventListener('contextmenu', (e) => e.preventDefault())
addEventListener('dragstart', (e) => e.preventDefault())

if (inShell) setInterval(() => void shell.alive(), 5000)

const { default: Screen } = location.pathname.startsWith('/seat') ? await import('./seat/Seat.svelte') : await import('./counter/Counter.svelte')
mount(Screen, { target: document.getElementById('app')! })
