const $ = id => document.getElementById(id)
const simulate = createWorld(Uint8Array.from(atob(binary), c => c.charCodeAt(0)))
const omit = new Set()
let current = 0, base, run, selected, view = '人物', mode = '全部', chain = null
let passages

function el(tag, text = '', cls = '') {
  const x = document.createElement(tag)
  x.textContent = text
  x.className = cls
  return x
}
function btn(label, action, cls = '') {
  const b = el('button', label, cls)
  b.onclick = action
  return b
}
const scene = () => run.byId.get(selected)
const hasThread = r => r.changes.some(c => c.key.startsWith('伏笔 '))
const mark = name => books[current].split(/\r?\n/).find(x => x.startsWith('# ' + name + ' '))?.slice(name.length+3).trim()

function choose(id) {
  if (id && !run.byId.has(id)) return
  selected = id
  showDetail()
  showState()
  syncPanel()
  let active
  for (const button of $('list').children) {
    const match = button.dataset.id === selected
    button.classList.toggle('on', match)
    if (match) active = button
  }
  if (!active && id && (chain || mode!=='全部' || $('search').value)) {
    mode='全部'
    chain=null
    $('search').value=''
    renderList()
    active=[...$('list').children].find(b=>b.dataset.id===selected)
  }
  if (active) {
    const a = active.getBoundingClientRect(), box = $('list').getBoundingClientRect()
    if (a.top < box.top || a.bottom > box.bottom) $('list').scrollTop += a.top - box.top - box.height / 3
  }
}
function renderList() {
  const q = $('search').value.trim().toLowerCase()
  let count = 0
  const fragment = document.createDocumentFragment()
  for (const r of run.events) {
    if (chain && !chain.has(r.id)) continue
    if (mode === '抉择' && !r.choice) continue
    if (mode === '反应' && !['到期','周期','反应'].includes(r.kind)) continue
    if (mode === '伏笔' && !hasThread(r)) continue
    if (q && ![r.id,r.title,r.actor,r.people,r.places,r.choice,...r.route,r.passage?.text,...r.changes.map(c=>c.key+' '+c.after)].join(' ').toLowerCase().includes(q)) continue
    const b = btn('', () => choose(r.id), selected === r.id ? 'on' : '')
    b.dataset.id = r.id
    const text = el('div')
    const sub = el('small', r.kind + ' · ' + r.id, r.choice ? 'decide' : '')
    if (r.choice) sub.append(el('em', r.choice))
    text.append(sub, el('b', r.title))
    b.append(el('span', r.time, 'tick'), text)
    b.title = r.title
    fragment.append(b)
    count++
  }
  $('count').textContent = count + ' / ' + run.events.length
  if (!count) fragment.append(el('p','没有匹配事件','note'))
  $('list').replaceChildren(fragment)
  for (const b of $('filters').children) b.classList.toggle('on', b.dataset.mode === mode)
}
function pair(label,text,changed = false) {
  const row = el('div','','pair')
  row.append(el('dt',label),el('dd',text,changed ? 'changed' : ''))
  return row
}

function showState() {
  for (const b of $('views').children) b.classList.toggle('on', b.dataset.view === view)
  const index = scene()?.index ?? -1
  $('instant').textContent = index < 0 ? '开场前' : '时刻 ' + scene().time + ' · 事后'
  $('slider').max = run.events.length - 1
  $('slider').disabled = !run.events.length
  $('slider').value = index
  const now = stateAt(run,index)
  const changed = new Set(scene()?.changes.map(c=>c.key))
  const box = $('state')
  box.replaceChildren()
  const sections = {
    人物:['性格','属性','关系','能力','位置'],世界:['资源','状态','物品','路况'],
    社会:['人口','公款','库存','单价','缺口','势力','技术'],家族:['婚姻','亲子'],
    伏笔:['伏笔'],信息:['真相','认知','知情','猜想']
  }
  for (const prefix of sections[view]) {
    const entries = [...now].filter(([k,v])=>k.startsWith(prefix+' ') && visibleAt(k,now) && !(prefix==='位置' && v==='未限定地点' && !run.history.has(k)))
    if (!entries.length) continue
    box.append(el('h3',prefix))
    const list = el('div')
    for (const [k,v] of entries) {
      const path = (run.history.get(k) || []).filter(x=>x.event.index<=index)
      const row = el('dl')
      row.append(pair(k.slice(prefix.length+1),v,changed.has(k)))
      if (view === '伏笔') {
        list.append(row)
        for (const {event} of path) list.append(link(event.id))
      } else if (path.length) {
        const more = el('details'), summary = el('summary')
        summary.append(row)
        more.append(summary)
        if (run.initial.has(k)) more.append(el('span', '开场 · '+run.initial.get(k), 'note'))
        for (const {event,value} of path) {
          const jump = link(event.id)
          jump.textContent = event.time+' · '+event.title+' → '+value
          more.append(jump)
        }
        list.append(more)
      } else list.append(row)
    }
    box.append(list)
  }
  if(view==='伏笔' && run.threads.length)box.prepend(btn('查看全书伏笔与后续引用',openLedger,'pill'))
  if (!box.children.length) box.append(el('p','截至这一刻还没有记录。','note'))
}

function link(id) {
  const r = run.byId.get(id)
  return btn(r.id + ' · ' + (r.choice || r.title), () => {
    if (chain && !chain.has(id)) {chain=null;renderList()}
    choose(id)
  }, 'pill')
}
function group(name,content) {
  const div = el('div','','group')
  div.append(el('h3',name),content)
  $('detail').append(div)
}
function neighbors(label,ids) {
  if (!ids.length) return
  const row = el('div','','choices')
  for (const id of ids) row.append(link(id))
  group(label,row)
}
function trace() {
  if (chain) chain=null
  else {
    chain=new Set([selected])
    for (let i=scene().index;i>=0;i--) {
      const e=run.events[i]
      if (chain.has(e.id)) for(const id of e.parents) chain.add(id)
    }
  }
  mode='全部'
  $('search').value=''
  renderList()
  choose(selected)
}
function showDetail() {
  const r = scene(), box = $('detail')
  box.replaceChildren()
  $('prev').disabled = !r
  $('next').disabled = (r?.index ?? -1) + 1 >= run.events.length
  if (!r) {
    $('tag').textContent='开场前'
    box.append(el('h1',run.events.length ? '第一件事发生之前' : '尚无可执行事件'))
    if (run.events.length) neighbors('从这里开始',[run.events[0].id])
    return
  }
  $('tag').textContent = r.kind + '　/　' + r.id
  const here = [r.people.split(' ').join('、'), r.places.split(' ').join('、')].filter(Boolean)
  box.append(el('h1',r.title),el('div',['时刻 '+r.time,...here].join('　·　'),'crumb'))
  if (r.choice) {
    const focus = el('div','','focus')
    focus.append(el('small',r.actor+' 的决定'),el('b',r.choice))
    if (r.route.length>1) {
      const route=el('div','','route')
      r.route.forEach((name,i)=>{
        if(i) route.append(' → ')
        route.append(el('span',name))
      })
      focus.append(route,el('small','先执行第一步，下次行动时重新判断。'))
    }
    const original = base.byId.get(r.id)?.choice
    if (original && original !== r.choice) focus.append(el('p','原先的选择是「' + original + '」'))
    box.append(focus)
  }
  if (r.passage) {
    const p=el('details','','excerpt')
    p.append(el('summary','第 '+r.passage.order+' 段 · '+r.passage.pov+' 视角'),el('p',r.passage.text))
    p.append(btn('进入这一节',()=>{readIndex=run.pages.indexOf(r.passage);$('lens').value='读者';openPanel('narrative')},'pill'))
    for(const clue of r.passage.reveals) p.append(el('div',clue.topic+' · '+clue.value))
    box.append(p)
  }
  const line = definition(r.id)?.line
  const text = passages.get(line)
  if (text) {
    const more = el('details','','excerpt')
    more.append(el('summary','前一段正文'),el('p',text))
    box.append(more)
  }
  neighbors('直接前因',r.parents)
  if (r.reasons.length) {
    const list = el('ul')
    for (const text of r.reasons) list.append(el('li',text,text.startsWith('放弃')?'warm':''))
    group('判断依据',list)
  }
  if (r.changes.length) {
    const list = el('dl')
    for (const c of r.changes) list.append(pair(c.key,c.before+' → '+c.after))
    group('本次变化',list)
  }
  if (r.deliveries.length) {
    const list=el('ul')
    for(const d of r.deliveries) list.append(el('li','时刻 '+d.time+' · '+d.title))
    group('已安排',list)
  }
  neighbors('直接影响',r.children)
  const actions = el('div','','row')
  actions.append(btn(chain ? '显示所有事件' : '追溯全部前因',trace))
  if (line) actions.append(btn('定位源稿',()=>editor(books[current],false,line)))
  actions.append(btn('看因果图',()=>openPanel('network')))
  if (base.plan.has(r.id)) actions.append(btn('试删此事',()=>removeEvent(r.id),'primary'))
  else actions.append(el('span','由上游事件自动产生','note'))
  box.append(actions)
}
function referenceRun() {
  return omit.size ? base : originals.get(current)?.run
}
function showResult() {
  const panel = $('result')
  panel.replaceChildren()
  panel.classList.toggle('bad',Boolean(run.issues.length))
  const state = stateAt(run)
  const items = [['事件',run.events.length],['因果边',run.links],['抉择',run.events.filter(r=>r.choice).length],['伏笔',[...state.keys()].filter(k=>k.startsWith('伏笔 ')).length]]
  $('stats').replaceChildren()
  for (const [name,value] of items) {
    const piece = name==='伏笔'&&value ? btn('',openLedger,'threadCount') : el('span')
    piece.append(el('b',value), ' '+name)
    $('stats').append(piece)
  }
  const total=run.asleep.length
  if (run.issues.length) {
    const pending=run.issues.every(x=>x.startsWith('伏笔 ') && x.includes(' 未回收，埋于 '))
    panel.append(el('strong',pending?'待回收 · 尚未合卷':'发现冲突'),run.issues.join('　'))
  }
  else panel.append(el('strong','✓　合卷通过'),'已满足本作的结局条件。')
  if (total) {
    const info=el('details')
    info.append(el('summary',total+' 项反应未触发，查看原因'))
    for (const {id,reason} of run.asleep) info.append(el('div',id+' · '+run.plan.get(id).title+'　'+reason))
    panel.append(info)
  }
  const original=referenceRun()
  if(!original)return
  const removed=el('div')
  if(!omit.size){
    removed.append(btn('返回原稿',()=>setBook(originals.get(current).index),'back'),'与另开试稿时的原稿比较')
  }
  for(const id of omit) removed.append(btn('恢复 '+id,()=>{omit.delete(id);replay()},'back'))
  panel.append(removed)
  const diffs=run.events.filter(r=>r.choice && r.choice!==original.byId.get(r.id)?.choice)
  for(const r of diffs) panel.append(btn(r.actor + '　' + (original.byId.get(r.id)?.choice || '未行动')+' → '+r.choice,()=>goEvent(r.id),'back'))
  if (!run.issues.length && !original.issues.length) {
    const old=stateAt(original)
    const changed=changedKeys(old,state)
    const more=el('details')
    more.append(el('summary','合卷时有 '+changed.length+' 项状态不同，展开比较'))
    for(const k of changed) more.append(el('div',k+'　'+(old.get(k)??'无')+' → '+(state.get(k)??'无')))
    panel.append(more)
  }
}
function removeEvent(id) {
  if (!id) return
  omit.add(id)
  replay()
}
function replay() {
  run=omit.size ? simulate(books[current],omit) : base
  showResult()
  renderLedger()
  $('branch').replaceChildren()
  for(const p of base.plan.values()) if(!omit.has(p.id))
    $('branch').add(new Option(p.id+' · '+p.title,p.id))
  $('test').disabled=!$('branch').options.length
  $('auditStart').disabled=Boolean(base.issues.length)
  $('auditStart').title=base.issues.length?'修正原稿的冲突后可逐笔试删':'每次只移除一项，比较所有结果'
  $('restore').disabled=!omit.size
  if(!omit.size && base.plan.has(mark('试删'))) $('branch').value=mark('试删')
  const altered=run.events.find(r=>r.choice && r.choice!==base.byId.get(r.id)?.choice)
  selected=(altered || (run.issues.length ? run.events.at(-1):run.byId.get(mark('聚焦'))) || run.events[0])?.id
  chain=null
  mode='全部'
  $('search').value=''
  renderList()
  resetPanel()
  if (selected) choose(selected)
  else {showState();showDetail();syncPanel()}
}

function setBook(index, result) {
  current=index
  base=result || simulate(books[index])
  passages=excerptIndex(books[index])
  $('book').value=String(index)
  const option=$('book').options[index]
  option.textContent=(base.title || '待修订的世界')+(option.dataset.suffix||'')
  document.title='小说世界引擎 · '+base.title
  view='人物'
  panel='events'
  omit.clear()
  $('tips').textContent=mark('说明') || '本作时间按作者定义的单位排序。展开世界状态里的数值可以查看它的来历。'
  replay()
}
$('test').onclick=()=>removeEvent($('branch').value)
$('restore').onclick=()=>{omit.clear();replay()}
$('book').onchange=()=>setBook(Number($('book').value))
$('filters').onclick=e=>{
  if(e.target.dataset.mode){
    mode=e.target.dataset.mode
    chain=null
    renderList()
    showDetail()
  }
}
$('views').onclick=e=>{
  if(e.target.dataset.view){view=e.target.dataset.view;showState();$('state').scrollTop=0}
}
$('search').oninput=renderList
$('first').onclick=()=>choose(null)
$('prev').onclick=()=>choose(run.events[scene().index-1]?.id)
$('next').onclick=()=>choose(run.events[(scene()?.index ?? -1)+1]?.id)
$('slider').oninput=()=>choose(run.events[Number($('slider').value)]?.id)
$('last').onclick=()=>choose(run.events.at(-1)?.id)
