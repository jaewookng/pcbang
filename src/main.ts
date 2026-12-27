import { mount } from 'svelte'
import './app.css'
import Counter from './counter/Counter.svelte'
import './lib/habits'

mount(Counter, { target: document.getElementById('app')! })
