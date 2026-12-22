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
          parents, evidence:new Map(), children: [], reasons: [], changes: [], route: [], deliveries: [], index: run.events.length }
        run.byId.set(a, last)
        run.events.push(last)
        for (const p of parents) run.byId.get(p).children.push(a)
        run.links += parents.length
        break
      }
      case '关联': last.evidence.set(a,b); break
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

export const pendingThread = issue => issue.startsWith('伏笔 ') && issue.includes(' 未回收，埋于 ')

function changedFields(old,event){
  const fields=[]
  if(event.time!==old.time)fields.push('时刻 '+old.time+' → '+event.time)
  if(event.choice!==old.choice)fields.push('选择 '+(old.choice||'无')+' → '+(event.choice||'无'))
  for(const [key,label] of Object.entries({
    title:'事件说明',actor:'决策人',people:'参与者',places:'地点',kind:'类型',route:'计划',passage:'读者线索',
    deliveries:'在途事项',reasons:'判断依据',parents:'前因'
  }))if(JSON.stringify(old[key])!==JSON.stringify(event[key]))fields.push(label)
  if(!fields.includes('前因') && event.parents.some(id=>event.evidence.get(id)!==old.evidence.get(id)))fields.push('关联类型')
  const changes=r=>new Map(r.changes.map(c=>[c.key,c.before+' → '+c.after]))
  const a=changes(old), b=changes(event)
  for(const key of changedKeys(a,b))
    fields.push(key+'（原稿 '+(a.get(key)??'无写入')+'，改稿 '+(b.get(key)??'无写入')+'）')
  return fields
}

// 校验失败时执行可能只到半途，不能把尚未跑到的记录列为删除。
export function compareRuns(before,after,{serial=false}={}) {
  const issues = r=>r.issues.filter(message=>!serial || !pendingThread(message))
  const errors=[...issues(before).map(s=>'原稿 · '+s),...issues(after).map(s=>'改稿 · '+s)]
  const report={baseline:before.title,title:after.title,serial,errors,events:[],states:[],pending:after.issues.filter(pendingThread)}
  if(errors.length)return report
  const shared=before.events.filter(e=>after.byId.has(e.id))
  let index=0
  for(const event of after.events){
    const old=before.byId.get(event.id)
    const fields=old?changedFields(old,event):['新增']
    if(old && shared[index++].id!==event.id)fields.unshift('先后顺序')
    if(fields.length)report.events.push({id:event.id,line:after.plan.get(event.id)?.line,fields})
  }
  for(const e of before.events)if(!after.byId.has(e.id))
    report.events.push({id:e.id,originalLine:before.plan.get(e.id)?.line,fields:['不再发生']})
  const a=stateAt(before), b=stateAt(after)
  for(const key of changedKeys(a,b))
    report.states.push({key,before:a.get(key)??null,after:b.get(key)??null})
  return report
}

export function summaryOf(report) {
  if(report.errors.length)return '校验未通过，已停止比较。'
  return report.events.length+' 条执行记录改变，'+report.states.length+' 项终态不同。'
}
