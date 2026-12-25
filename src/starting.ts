import { mount } from 'svelte'
import './app.css'
import Starting from './shell/Starting.svelte'

addEventListener('contextmenu', (e) => e.preventDefault())

mount(Starting, { target: document.getElementById('app')! })
