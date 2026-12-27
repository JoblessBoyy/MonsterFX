import './app.css'
import { mount } from 'svelte'
import App from './App.svelte'
import { rpc } from './lib/rpc'

const report = (t: string) => rpc('report', { text: t }).catch(() => {})
addEventListener('error', (e) => report(`${e.message} at ${e.filename}:${e.lineno}`))
addEventListener('unhandledrejection', (e) => report(`unhandled: ${e.reason?.stack ?? e.reason}`))
// The web view's own menu and drop handling have no place in an editor.
addEventListener('contextmenu', (e) => { if (!(e.target as HTMLElement).closest('input,textarea')) e.preventDefault() })
addEventListener('dragover', (e) => e.preventDefault())
addEventListener('drop', (e) => e.preventDefault())
mount(App, { target: document.getElementById('app')! })
