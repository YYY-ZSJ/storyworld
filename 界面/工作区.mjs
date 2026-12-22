let panel='events'
let readIndex=0
const panels=[...$('panels').children]

function definition(id) {
  return base.plan.get(id) || (id.startsWith('@周期/') ? base.plan.get(id.split('/')[1]) : undefined)
}
function resetPanel() {
  graphHistory.length=0
  readIndex=0
  const cast=persons(run.initial).map(p=>[p,p+' · 人物'])
  optionsFor($('lens'),[['读者','读者 · 按叙述顺序'],['作者','作者 · 对照真相'],...cast])
  $('lens').value=run.pages.length?'读者':'作者'
  optionsFor($('briefView'),[['作者','作者 · 世界全局'],['读者','读者 · 已读内容'],...cast])
  $('briefView').value='作者'
  $('metric').replaceChildren()
  $('serial').checked=false
  $('addition').value=writingDrafts.get(current)||''
  clearReview()
}
function openPanel(name) {
  panel=name
  syncPanel()
}
function syncPanel(){
  for(const b of panels){
    const active=b.dataset.panel===panel
    $(b.dataset.panel).hidden=!active
    b.classList.toggle('chosen',active)
    b.setAttribute('aria-pressed',String(active))
  }
  const isRead=panel==='narrative'
  const privateReading=isRead && $('lens').value!=='作者'
  document.body.classList.toggle('immersive',privateReading)
  const showTime=panel!=='events' && (!isRead || $('lens').value!=='读者')
  $('cursor').hidden=!showTime
  $('cursorEvent').title=privateReading?'回到作者的事件推演':'点击查看这件事'
  if(showTime){
    const i=scene()?.index??-1
    $('timeline').max=run.events.length-1
    $('timeline').value=i
    $('backOne').disabled=i<0
    $('forwardOne').disabled=i>=run.events.length-1
    $('cursorEvent').textContent=scene()?'时刻 '+scene().time+(privateReading?' · 返回推演':' · '+scene().title):'开场前 · 返回推演'
  }
  if (panel==='network') drawGraph()
  if (panel==='society') drawSociety()
  if (isRead) drawReading()
  if (panel==='studio') drawStudio()
}
function goEvent(id){
  panel='events'
  choose(id)
}
function setClock(i){
  if(i>=-1 && i<run.events.length) choose(run.events[i]?.id)
}
function metricLabel(k){
  return k.replace(/^属性 |^状态 |^性格 /,'')
}
function optionsFor(select,items,preferred){
  const prior=select.value
  select.replaceChildren()
  for(const [key,name] of items) select.add(new Option(name,key))
  const keys=items.map(x=>x[0])
  select.value=keys.includes(prior)?prior:(keys.includes(preferred)?preferred:keys[0])
}
// 待登场人物的性格和数值是预置初值，不能当作当时存在的经历展示。
function visibleAt(key,state){
  const [type,first,,second]=key.split(' ')
  if(!['性格','属性','关系'].includes(type))return true
  if(state.get('位置 '+first)==='未登场')return false
  return type!=='关系' || state.get('位置 '+second)!=='未登场'
}
function persons(snapshot){
  return [...snapshot].filter(([k])=>k.startsWith('位置 ')).map(([k])=>k.slice(3))
}
for(const b of panels)b.onclick=()=>openPanel(b.dataset.panel)
$('cursorEvent').onclick=()=>openPanel('events')
$('timeline').oninput=()=>setClock(Number($('timeline').value))
$('begin').onclick=()=>setClock(-1)
$('finish').onclick=()=>setClock(run.events.length-1)
$('backOne').onclick=()=>setClock((scene()?.index??-1)-1)
$('forwardOne').onclick=()=>setClock((scene()?.index??-1)+1)
