const statisticKinds=['单价','人口','库存','公款','缺口','势力','资源','属性','性格','关系']
function showMetric(key) {
  const box=$('chart')
  box.replaceChildren()
  if(!key){box.append(el('p','还没有可比较的数值。','note'));return}
  const series=book=>[{time:'0',value:book.initial.get(key)},...(book.history.get(key)||[]).map(c=>({
    time:c.event.time,value:c.value,id:c.event.id
  }))].filter(p=>p.value!==undefined)
  const reference=referenceRun()
  const line=series(run), old=reference?series(reference):[]
  const times=[...line,...old].map(p=>Number(p.time)), values=[...line,...old].map(p=>Number(p.value))
  const end=times.reduce((a,b)=>Math.max(a,b),Math.max(1,Number(run.events.at(-1)?.time||0),Number(reference?.events.at(-1)?.time||0)))
  let low=values.reduce((a,b)=>Math.min(a,b)), high=values.reduce((a,b)=>Math.max(a,b))
  if(low===high){high+=1;low-=1}
  const side=Math.max(330,box.clientWidth), left=51, right=side-20, top=21, bottom=181
  const x=t=>left+(right-left)*Number(t)/end
  const y=v=>bottom-(bottom-top)*(Number(v)-low)/(high-low || 1)
  const svg=svgNode('svg',{viewBox:'0 0 '+side+' 218',role:'img','aria-label':key+'随故事时间变化'})
  for(const n of new Set([low,Math.round((low+high)/2),high])){
    svg.append(svgNode('path',{d:'M'+left+' '+y(n)+' H'+right,stroke:'#dde5de'}))
    svg.append(svgNode('text',{x:left-10,y:y(n)+4,'text-anchor':'end'},String(n)))
  }
  const draw=(points,color,style,endTime)=>{
    if(!points.length)return
    const d=points.map(({time,value},i)=>(i?' H'+x(time)+' V':'M'+x(time)+' ')+y(value)).join('')+' H'+x(endTime)
    svg.append(svgNode('path',{d,fill:'none',stroke:color,'stroke-width':2.5,'stroke-dasharray':style}))
  }
  draw(old,'#ce9454','5 4',reference?.events.at(-1)?.time || '0')
  draw(line,'#167266','none',run.events.at(-1)?.time || '0')
  const cursor=x(scene()?.time??0)
  svg.append(svgNode('path',{d:'M'+cursor+' 9 V'+(bottom+5),stroke:'#536d76','stroke-dasharray':'3 4'}))
  for(const p of line){
    const dot=svgNode('circle',{cx:x(p.time),cy:y(p.value),r:4,fill:'#126760',stroke:'#fffef9','stroke-width':1.3})
    dot.append(svgNode('title',{},'时刻 '+p.time+' · '+p.value))
    dot.onclick=()=>choose(p.id)
    svg.append(dot)
  }
  svg.append(svgNode('text',{x:left,y:207},'开场'),svgNode('text',{x:right,y:207,'text-anchor':'end'},'时刻 '+end))
  const value=stateAt(run,scene()?.index??-1).get(key)
  const legend=el('div','','legend')
  legend.append(el('b','当前 '+(value??'未登记')),el('span','实线 · 本次演算'))
  if(old.length)legend.append(el('span','虚线 · 原稿','warm'))
  box.append(legend,svg,el('p','竖线标记所选时刻。点击实线圆点回到变动时刻。','note'))
}
function drawRoutes(now){
  const panel=$('routes')
  panel.replaceChildren()
  const index=scene()?.index??-1
  const roads=[...now].filter(([k])=>k.startsWith('路况 '))
  if(roads.length)panel.append(el('h3','道路通行'))
  for(const [key,value] of roads){
    const last=run.history.get(key)?.findLast(c=>c.event.index<=index)
    const item=last ? btn('',()=>goEvent(last.event.id),'road') : el('div','','road')
    item.append(el('span',key.slice(3)),el('b',value,value.startsWith('封闭')?'warm':''))
    if(last)item.title='查看路况改变的原因'
    panel.append(item)
  }
  const pending=[]
  for(const r of run.events){
    if(r.index>index)break
    for(const delivery of r.deliveries){
      if((run.byId.get(delivery.id)?.index??Infinity)>index)pending.push({from:r.id,...delivery})
    }
  }
  if(pending.length)panel.append(el('h3','在途事项 · 点按查看出发原因'))
  pending.sort((a,b)=>a.time.length-b.time.length || a.time.localeCompare(b.time))
  for(const d of pending)panel.append(btn('预计时刻 '+d.time+' · '+d.title,()=>goEvent(d.from),'readingItem'))
}
function drawMarkets(now){
  const box=$('markets')
  box.replaceChildren()
  const towns=[...now.keys()].filter(key=>key.startsWith('人口 ')).map(key=>key.slice(3))
  for(const town of towns){
    const card=el('div','','town')
    card.append(el('h3',town))
    const list=el('div','','townGrid')
    for(const [key,value] of now){
      const [type,city,name]=key.split(' ')
      if(city!==town||!['人口','公款','库存','单价','缺口','技术','势力'].includes(type))continue
      const title=(name?name+' ':'')+type
      const b=type==='技术'?el('div'):btn('',()=>{$('metric').value=key;showMetric(key)})
      b.append(el('small',title),el('b',value))
      list.append(b)
    }
    card.append(list)
    box.append(card)
  }
  if(!towns.length)box.append(el('p','本作未登记市镇。上方可选人物和资源指标。','note'))
}
function drawFamily(now){
  const box=$('family')
  box.replaceChildren()
  const {children,parents,couples,items,ranks}=familyTree(now)
  const people=persons(now).filter(p=>now.get('位置 '+p)!=='未登场')
  const related=people.filter(p=>ranks.has(p))
  const appendPerson=(p,box)=>{
    const card=el('div','','person')
    const age=now.get('属性 '+p+' 年龄'), place=now.get('位置 '+p)
    card.append(el('b',p))
    const note=[age!==undefined?age+' 岁':'',place!=='未限定地点'?place:''].filter(Boolean)
    if(note.length)card.append(el('span',note.join(' · ')))
    if(parents.has(p))card.append(el('small','家长　'+parents.get(p).join('、')))
    if(children.has(p))card.append(el('small','子女　'+children.get(p).join('、')))
    if(items.has(p))card.append(el('small',(place==='已离世'?'遗留　':'持有　')+items.get(p).join('、')))
    card.append(btn('查经历',()=>{
      const before=scene()?.index??-1
      chain=null;mode='全部';$('search').value=p;renderList()
      const entries=[...$('list').children].map(b=>run.byId.get(b.dataset.id)).filter(Boolean)
      const last=entries.findLast(r=>r.index<=before)
      goEvent(last?.id??entries[0]?.id)
      $('events').scrollIntoView({block:'start'})
    }))
    box.append(card)
  }
  for(const generation of [...new Set(ranks.values())].sort((a,b)=>a-b)){
    const row=el('div','','familyRow')
    box.append(el('h3',generation?'第 '+generation+' 代':'亲属关系 · 不分代'),row)
    for(const p of related.filter(p=>ranks.get(p)===generation))appendPerson(p,row)
  }
  for(const text of couples)box.append(el('p',text,'pairNote'))
  const others=people.filter(p=>!ranks.has(p))
  if(others.length){
    const row=el('div','','familyRow')
    box.append(el('h3',related.length?'其他人物':'已登场的人物'),row)
    others.forEach(p=>appendPerson(p,row))
  }
  if(!people.length)box.append(el('p','这一刻还没有人物登场。','note'))
}
function drawSociety(){
  const now=stateAt(run,scene()?.index??-1)
  const metrics=[]
  for(const prefix of statisticKinds)for(const k of run.initial.keys()){
    if(k.startsWith(prefix+' ') && visibleAt(k,now))metrics.push([k,metricLabel(k)])
  }
  optionsFor($('metric'),metrics)
  $('metric').disabled=!metrics.length
  showMetric($('metric').value)
  drawRoutes(now)
  drawMarkets(now)
  drawFamily(now)
}
$('metric').onchange=()=>showMetric($('metric').value)
window.addEventListener('resize',()=>{
  if(panel==='society')showMetric($('metric').value)
  if(panel==='network')drawGraph()
})
