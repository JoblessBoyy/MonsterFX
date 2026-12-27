<script lang="ts">
  import * as st from '../lib/store.svelte'
  import { S } from '../lib/store.svelte'
  import { asker } from '../lib/ask.svelte'
  import { drag } from '../lib/drag.svelte'
  import { T, match } from '../lib/i18n.svelte'
  import { ACTIONS, keyOf, keyText } from '../lib/actions.svelte'
  import Icon from './Icon.svelte'
  import Modals from './Modals.svelte'
  let val = $state(''), q = $state(''), ix = $state(0)
  $effect(() => { val = asker.q?.input ?? '' })
  $effect(() => { if (S.palette) { q = ''; ix = 0 } })
  const cmds = $derived.by(() => {
    if (!S.palette) return []
    const a = ACTIONS.filter((a) => a.id !== 'palette' && (!a.when || a.when())).map((a) => ({ label: T(a.label), group: T(a.group), key: keyOf(a), run: a.run, en: a.label }))
    const lib = q.length < 2 || !S.doc ? [] : (['effect', 'transition', 'overlay'] as const).flatMap((k) => st.defs(k).map((d) => ({ label: d.name, group: T(k === 'effect' ? 'Effects' : k === 'transition' ? 'Transitions' : 'Overlays'), key: '', run: () => (k === 'effect' ? st.addEffect(d.id) : k === 'transition' ? st.addTransition(d.id) : st.addOverlay(d.id)), en: `${T(d.name)} ${d.tags.join(' ')}` })))
    return [...a, ...lib].filter((x) => !q || match(q, x.label, x.en, x.group)).slice(0, 60)
  })
  const go = (c: any) => { S.palette = false; void c?.run() }
  const focus = (el: HTMLElement) => { const was = document.activeElement as HTMLElement | null; (el.querySelector<HTMLElement>('[data-first],input,textarea') ?? el.querySelector<HTMLElement>('button'))?.focus(); return { destroy: () => was?.focus?.() } }
  /** Keep Tab inside an open dialog. */
  function trap(e: KeyboardEvent) { if (e.key !== 'Tab') return; const l = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('button:not(:disabled),input,select,textarea,[href]')].filter((x) => x.offsetParent); if (!l.length) return; const a = document.activeElement; if (e.shiftKey && a === l[0]) { e.preventDefault(); l.at(-1)!.focus() } else if (!e.shiftKey && a === l.at(-1)) { e.preventDefault(); l[0].focus() } }
  function place(el: HTMLElement, m: st.Menu) { const f = () => { const r = el.getBoundingClientRect(); el.style.left = Math.max(4, Math.min(m.x, innerWidth - r.width - 6)) + 'px'; el.style.top = Math.max(4, Math.min(m.y, innerHeight - r.height - 6)) + 'px' }; f(); el.querySelector<HTMLElement>('button:not(:disabled)')?.focus(); return { update(n: st.Menu) { m = n; f() } } }
  const arrows = (e: KeyboardEvent) => { const l = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('button:not(:disabled)')], i = l.indexOf(document.activeElement as HTMLElement); if (e.key === 'ArrowDown') { e.preventDefault(); l[(i + 1) % l.length]?.focus() } else if (e.key === 'ArrowUp') { e.preventDefault(); l[(i - 1 + l.length) % l.length]?.focus() } else if (e.key === 'Escape') { e.stopPropagation(); S.menu = null } }
</script>
<svelte:window onpointerdown={(e) => { if (S.menu && !(e.target as HTMLElement).closest('.menu')) S.menu = null }} onblur={() => (S.menu = null)} />
{#if S.modal}<div class="back"><div class="dlg" role="dialog" aria-modal="true" tabindex="-1" use:focus onkeydown={(e) => { trap(e); if (e.key === 'Escape') { e.stopPropagation(); S.modal = null } }}><Modals /></div></div>{/if}
{#if asker.q}{@const a = asker.q}
  <div class="back ask"><div class="dlg small" role="alertdialog" aria-modal="true" aria-label={a.title} tabindex="-1" use:focus onkeydown={(e) => { trap(e); if (e.key === 'Escape') { e.stopPropagation(); a.done(null) } }}>
    <h2>{a.title}</h2>{#if a.text}<p class="mut">{a.text}</p>{/if}{#if a.list}<ul>{#each a.list as l}<li>{l}</li>{/each}</ul>{/if}
    <form onsubmit={(e) => { e.preventDefault(); a.done(a.input !== undefined ? val : 'yes') }}>
      {#if a.input !== undefined}{#if a.multiline}<textarea class="in" rows="4" placeholder={a.hint} aria-label={a.title} bind:value={val} data-first></textarea>{:else}<input class="in" placeholder={a.hint} aria-label={a.title} bind:value={val} data-first />{/if}{/if}
      <div class="row foot"><button type="button" class="btn quiet" onclick={() => a.done(a.input !== undefined ? null : 'no')}>{a.no ?? T('Cancel')}</button>{#if a.other}<button type="button" class="btn" onclick={() => a.done('other')}>{a.other}</button>{/if}<button class="btn {a.danger ? 'danger' : 'pri'}" data-first={a.input === undefined || undefined}>{a.yes ?? T('OK')}</button></div>
    </form></div></div>{/if}
{#if S.palette}<div class="back top" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && (S.palette = false)}><div class="dlg pal" role="dialog" aria-label={T('Search commands')} tabindex="-1" use:focus onkeydown={(e) => { if (e.key === 'Escape') S.palette = false; else if (e.key === 'ArrowDown') { e.preventDefault(); ix = Math.min(ix + 1, cmds.length - 1) } else if (e.key === 'ArrowUp') { e.preventDefault(); ix = Math.max(0, ix - 1) } else if (e.key === 'Enter') { e.preventDefault(); go(cmds[ix]) } }}>
  <input class="in big" placeholder={T('Search commands, effects, transitions and overlays')} aria-label={T('Search commands')} bind:value={q} oninput={() => (ix = 0)} />
  <div class="scroll res" role="listbox" aria-label={T('Results')}>{#each cmds as c, i}<button role="option" aria-selected={i === ix} class:on={i === ix} tabindex="-1" onpointermove={() => (ix = i)} onclick={() => go(c)}><span class="grow cut">{c.label}</span><span class="dim sm">{c.group}</span>{#if c.key}<span class="kbd">{keyText(c.key)}</span>{/if}</button>{:else}<p class="mut" style="padding:16px">{T('Nothing matches “{0}”.', q)}</p>{/each}</div></div></div>{/if}
{#if S.menu}{#key S.menu}<div class="menu scroll" role="menu" tabindex="-1" use:place={S.menu} onkeydown={arrows}>{@render items(S.menu.items)}</div>{/key}{/if}
{#snippet items(l: (st.MenuItem | null)[])}
  {#each l as m, i}{#if m}{#if m.sub}<div class="sub"><button role="menuitem" aria-haspopup="menu" disabled={!m.sub.length}><span class="grow">{m.label}</span><Icon n="right" s={12} flip /></button>{#if m.sub.length}<div class="menu scroll" role="menu">{@render items(m.sub)}</div>{/if}</div>
    {:else}<button role="menuitem" disabled={m.off} class:danger={m.danger} onclick={() => { S.menu = null; m.run?.() }}><span class="ck">{#if m.on}<Icon n="check" s={13} />{/if}</span><span class="grow cut">{m.label}</span>{#if m.key}<span class="dim sm ltr">{keyText(m.key)}</span>{/if}</button>{/if}{:else if i && i < l.length - 1 && l[i - 1]}<hr />{/if}{/each}
{/snippet}
<div class="toasts" role="status" aria-live="polite">{#each S.toasts as t (t.id)}<div class="toast {t.level}"><Icon n={t.level === 'ok' ? 'check' : t.level === 'info' ? 'info' : 'warn'} /><span class="grow">{t.text}</span>{#if t.action}<button class="btn quiet" onclick={() => { t.action!.run(); st.dismiss(t.id) }}>{t.action.label}</button>{/if}<button class="ib sm" aria-label={T('Close')} onclick={() => st.dismiss(t.id)}><Icon n="x" s={13} /></button></div>{/each}</div>
{#if drag.p}<div class="dg" style:left="{drag.x + 12}px" style:top="{drag.y + 10}px">{drag.p.label}</div>{/if}
{#if S.dropping}<div class="dropz"><div><Icon n="import" s={34} /><h2>{T('Drop to import')}</h2></div></div>{/if}
<style>
  .back { position: fixed; inset: 0; background: #000a; z-index: 70; display: grid; place-items: center; padding: 20px } .ask { z-index: 80 } .top { place-items: start center; padding-top: 12vh; z-index: 75 }
  .dlg { background: var(--s1); border: 1px solid var(--line2); border-radius: 14px; box-shadow: 0 24px 70px #0009; max-height: 88vh; max-width: min(94vw, 960px); display: flex; flex-direction: column; outline: none; overflow: hidden } .small { width: 440px; padding: 20px; gap: 10px } .small form { display: grid; gap: 14px } .foot { justify-content: flex-end; margin-top: 6px } ul { padding-inline-start: 18px }
  .pal { width: 600px } .big { border: 0; border-bottom: 1px solid var(--line); border-radius: 0; padding: 14px 18px; font-size: 15px } .res { padding: 6px; max-height: 50vh } .res button { display: flex; align-items: center; gap: 10px; width: 100%; padding: 7px 12px; border-radius: 7px } .res .on { background: var(--s3) }
  .menu { position: fixed; z-index: 90; min-width: 210px; max-width: 320px; max-height: 70vh; background: var(--s2); border: 1px solid var(--line2); border-radius: 9px; padding: 5px; box-shadow: 0 14px 40px #0009 } .menu button { display: flex; align-items: center; gap: 8px; width: 100%; padding: 5px 9px; border-radius: 6px; min-height: 28px } .menu button:hover:not(:disabled), .menu button:focus-visible { background: var(--s4); outline: none } .menu hr { border: 0; border-top: 1px solid var(--line2); margin: 5px 4px } .ck { width: 13px } .danger { color: var(--bad) }
  .sub { position: relative } .sub > button { padding-inline-start: 30px } .sub > .menu { display: none; position: fixed; translate: 200px -34px } :global([dir='rtl']) .sub > .menu { translate: -200px -34px } .sub:hover > .menu, .sub:focus-within > .menu { display: block }
  .toasts { position: fixed; inset-inline-end: 18px; bottom: 18px; z-index: 95; display: grid; gap: 8px; width: min(400px, 90vw) } .toast { display: flex; align-items: center; gap: 10px; background: var(--s3); border: 1px solid var(--line2); border-radius: 10px; padding: 8px 10px 8px 12px; box-shadow: 0 10px 30px #0007; overflow-wrap: anywhere } .toast > :global(svg) { color: var(--info) } .ok > :global(svg) { color: var(--ok) } .warning > :global(svg) { color: var(--warn) } .error > :global(svg) { color: var(--bad) }
  .dg { position: fixed; z-index: 99; pointer-events: none; background: var(--accent); color: #fff; border-radius: 7px; padding: 4px 10px; font-size: 12px; max-width: 240px } .dropz { position: fixed; inset: 0; z-index: 85; background: #0b0a14cc; display: grid; place-items: center; pointer-events: none } .dropz > div { border: 2px dashed var(--accent2); border-radius: 18px; padding: 46px 70px; display: grid; justify-items: center; gap: 12px; color: #fff }
</style>
