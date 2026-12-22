// 原生文件和网页共享 Rust 规则。这里只负责传递 UTF-8 与显示记录。
export function createWorld(bytes) {
  const api = new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports
  const encoder = new TextEncoder()
  const decoder = new TextDecoder()
  function request(method,payload) {
    const raw = encoder.encode(payload)
    const at = api.reserve_input(raw.length)
    new Uint8Array(api.memory.buffer,at,raw.length).set(raw)
    const length = method()
    return decoder.decode(new Uint8Array(api.memory.buffer,api.report_ptr(),length))
  }
  function checked(method,payload) {
    const result=request(method,payload)
    if (result.startsWith('错误\t')) throw Error(result.slice(3))
    return result
  }
  const replay = (source, omit = [], until = '') =>
    decodeRun(request(api.simulate,[[...omit].join(' '),until,source].join('\n')))
  replay.context=(source,{at,view,since,readTo,focus=[],limit,omit=[]}={})=>{
    const args=[]
    for(const [key,value] of [['at',at],['view',view],['since',since],['read-to',readTo],['limit',limit],...focus.map(x=>['focus',x])]){
      if(value===undefined)continue
      if(/\s/.test(String(value)))throw Error('写作参数不能含空白')
      args.push('--'+key,value===''?'@开场':value)
    }
    return checked(api.context,[[...omit].join(' '),args.join(' '),source].join('\n'))
  }
  replay.brief = (source, omit, id, view, order='') =>
    checked(api.brief,[[...omit].join(' '),id,view,view==='读者'?order:'',source].join('\n'))
  replay.review = (source,extra,id='',serial=false) => {
    const body = checked(serial?api.review_serial_chapter:api.review,[id,encoder.encode(source).length,source+extra].join('\n'))
    const split=body.indexOf('\n')
    const [,first,summary]=body.slice(0,split).split('\t')
    return {first,summary,source:body.slice(split+1)}
  }
  replay.startAudit = source => checked(api.start_audit,source)
  replay.auditOne = id => checked(api.audit_one,id).split('\t')
  replay.endAudit = api.end_audit
  return replay
}

function decodeRun(text) {
  const run = { title: '', initial: new Map(), history: new Map(), plan: new Map(), events: [], byId: new Map(),
    pages: [], threads: [], issues: [], asleep: [], links: 0 }
  let last
  for (const line of text.split('\n')) {
    const [type,a,b,c,d,e,f,g] = line.split('\t')
    switch (type) {
      case '世界': run.title = a; break
      case '初始': run.initial.set(a, b); break
      case '计划': run.plan.set(a, { id: a, time: b, title: c, line: Number(d) }); break
      case '记录': {
        const parents = g ? g.split(' ') : []
        last = { id: a, time: b, kind: c, title: d || a, actor: e, choice: f,
          parents, children: [], reasons: [], changes: [], route: [], deliveries: [], index: run.events.length }
        run.byId.set(a, last)
        run.events.push(last)
        for (const p of parents) run.byId.get(p).children.push(a)
        run.links += parents.length
        break
      }
      case '现场': last.people = a; last.places = b; break
      case '打算': last.route = a.split(' '); break
      case '在途': last.deliveries.push({id:a,time:b,title:c}); break
      case '叙述':
        last.passage = { order:a, pov:b, text:c, id:last.id, reveals:[], echoes:[] }
        run.pages.push(last.passage)
        break
      case '照应': last.passage.echoes.push({order:a,topic:b}); break
      case '揭示': last.passage.reveals.push({topic:a,value:b}); break
      case '依据': last.reasons.push(a); break
      case '变化':
        last.changes.push({ key:a, before:b, after:c })
        if (!run.history.has(a)) run.history.set(a, [])
        run.history.get(a).push({ event:last, value:c })
        break
      case '线索': run.threads.push({name:a,setup:b,payoff:c,impact:d}); break
      case '休眠': run.asleep.push({id:a,reason:b}); break
      case '错误': run.issues.push(a); break
    }
  }
  run.pages.sort((p,q)=>p.order.length-q.order.length || p.order.localeCompare(q.order))
  return run
}

export function stateAt(run, index = run.events.length - 1) {
  const state = new Map(run.initial)
  for (let i = 0; i <= index; i++)
    for (const c of run.events[i].changes) state.set(c.key, c.after)
  return state
}

export function changedKeys(a,b) {
  const keys = new Set([...a.keys(), ...b.keys()])
  return [...keys].filter(k=>a.get(k)!==b.get(k))
}
