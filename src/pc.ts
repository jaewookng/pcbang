import { mount } from 'svelte'
import './app.css'
import './lib/habits'
import Pc from './pc/Pc.svelte'

mount(Pc, { target: document.getElementById('app')! })
