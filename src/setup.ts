import { mount } from 'svelte'
import './app.css'
import { inShell, shell } from './lib/shell'
import Setup from './shell/Setup.svelte'

addEventListener('contextmenu', (e) => e.preventDefault())
if (inShell) setInterval(() => void shell.alive(), 5000)

mount(Setup, { target: document.getElementById('app')! })
