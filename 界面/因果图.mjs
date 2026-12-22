const graphHistory=[]
const edgeStyles=new Map([['必要前因',''],['状态来源','6 3'],['决策依据','7 3 2 3'],['状态覆盖','2 4']])
const NS='http://www.w3.org/2000/svg'
function svgNode(tag,attrs={},text) {
  const node=document.createElementNS(NS,tag)
  for(const [k,v] of Object.entries(attrs))node.setAttribute(k,v)
  if (text!==undefined) node.textContent=text
  return node
}

// 先按距离筛选，再按已执行事件的拓扑顺序排列，避免长短两条路径相交时箭头反向。
function layersFor(root,dir,depth) {
  const limit=300
  const chosen=new Map([[root.id,0]])
  let truncated=false
  const queue=[root]
  for(let i=0;i<queue.length;i++){
    const r=queue[i], level=chosen.get(r.id)
    if(depth && Math.abs(level)>=depth)continue
    const add=(id,d)=>{
      if(chosen.has(id))return
      if(chosen.size>=limit){truncated=true;return}
      chosen.set(id,level+d)
      queue.push(run.byId.get(id))
    }
    if(dir!=='after' && level<=0)r.parents.forEach(id=>add(id,-1))
    if(dir!=='before' && level>=0)r.children.forEach(id=>add(id,1))
  }
  queue.sort((a,b)=>a.index-b.index)
  for(const r of queue.slice().reverse()){
    if(r.index>=root.index)continue
    for(const c of r.children)if(chosen.has(c))chosen.set(r.id,Math.min(chosen.get(r.id),chosen.get(c)-1))
  }
  for(const r of queue){
    if(r.index<=root.index)continue
    for(const p of r.parents)if(chosen.has(p))chosen.set(r.id,Math.max(chosen.get(r.id),chosen.get(p)+1))
  }
  const columns=new Map()
  for (const r of queue){
    const level=chosen.get(r.id)
    if(!columns.has(level))columns.set(level,[])
    columns.get(level).push(r)
  }
  return {columns,truncated}
}

function drawGraph(){
  const root=scene(), canvas=$('graphCanvas'), scroll=$('graphScroll')
  canvas.replaceChildren()
  $('graphBack').disabled=!graphHistory.length
  if(!root){
    $('graphNote').textContent='请拖动时间轴，选择已经发生的事。'
    canvas.style.cssText=''
    return
  }
  const {columns,truncated}=layersFor(root,$('graphDir').value,Number($('depth').value))
  const first=Math.min(...columns.keys()), n=columns.size
  const margin=19, height=94, stepY=height+22
  const room=scroll.clientWidth-2*margin
  const gap=room>=n*186+(n-1)*58?58:(room>=n*166+(n-1)*36?36:26)
  const width=Math.min(186,Math.max(138,Math.floor((room-(n-1)*gap)/n)))
  const stepX=width+gap
  const w=Math.max(scroll.clientWidth,2*margin+n*stepX-(stepX-width))
  const h=Math.max(325,2*margin+Math.max(...[...columns.values()].map(col=>col.length))*stepY)
  canvas.style.width=w+'px'
  canvas.style.height=h+'px'
  const lines=svgNode('svg',{width:w,height:h,'aria-hidden':true})
  const marker=svgNode('marker',{id:'edgeArrow',markerWidth:7,markerHeight:7,refX:6,refY:3,orient:'auto'})
  marker.append(svgNode('path',{d:'M0 0 L6 3 L0 6 Z',fill:'#799d93'}))
  const defs=svgNode('defs')
  defs.append(marker)
  lines.append(defs)
  canvas.append(lines)
  const points=new Map()
  for(const [level,col] of columns){
    col.forEach((r,i)=>{
      const x=(w-((n-1)*stepX+width))/2+(level-first)*stepX
      const y=(h-(col.length-1)*stepY-height)/2+i*stepY
      points.set(r.id,{x,y,r})
      const item=btn('',()=>{
        if (r===root) {goEvent(r.id);return}
        graphHistory.push(root.id)
        choose(r.id)
      },'graphNode'+(r===root?' focal':r.choice?' decision':''))
      item.style.left=x+'px'
      item.style.top=y+'px'
      item.style.width=width+'px'
      item.style.height=height+'px'
      item.title=r.title
      item.append(el('small','时刻 '+r.time+' · '+r.kind),el('b',r.choice?r.actor+' · '+r.choice:r.title),el('span',r.id))
      canvas.append(item)
    })
  }
  let edges=0
  for (const {x,y,r} of points.values()){
    for(const id of r.children){
      const target=points.get(id)
      if(!target)continue
      edges++
      const sx=x+width, sy=y+height/2, tx=target.x-3, ty=target.y+height/2
      const bend=Math.min(95,(tx-sx)/2)
      const direct=root===r||id===root.id
      const path=svgNode('path',{d:'M'+sx+' '+sy+' C'+(sx+bend)+' '+sy+' '+(tx-bend)+' '+ty+' '+tx+' '+ty,
        fill:'none',stroke:direct?'#276c61':'#9fb8ac','stroke-width':direct?2:1.3,'marker-end':'url(#edgeArrow)'})
      const kind=target.r.evidence.get(r.id)
      const pattern=edgeStyles.get(kind)
      if(pattern)path.setAttribute('stroke-dasharray',pattern)
      path.append(svgNode('title',{},r.id+' → '+id+' · '+kind))
      lines.append(path)
    }
  }
  const focus=points.get(root.id)
  scroll.scrollLeft=focus.x+width/2-scroll.clientWidth/2
  scroll.scrollTop=focus.y+height/2-scroll.clientHeight/2
  $('graphNote').textContent=points.size+' 件事 · '+edges+' 条关联。实线为必要前因，虚线为状态来源，点划线为决策依据，点线为状态覆盖。'+(truncated?'当前只展开最近的 300 件事。':'')
}
$('graphDir').onchange=drawGraph
$('depth').onchange=drawGraph
$('graphBack').onclick=()=>{if(graphHistory.length)choose(graphHistory.pop())}

function openLedger(){
  openPanel('network')
  $('ledger').open=true
  $('ledger').scrollIntoView({block:'nearest'})
}

function renderLedger(){
  const target=$('ledgerBody')
  target.replaceChildren()
  $('ledger').hidden=!run.threads.length
  $('ledger').open=false
  const paid=run.threads.filter(t=>t.payoff).length
  $('ledgerTitle').textContent='伏笔清单 · 已回收 '+paid+' / '+run.threads.length
  const entry=(label,r)=>{
    const b=btn('',()=>goEvent(r.id),'ledgerJump')
    b.append(el('small',label+' · 时刻 '+r.time+' · '+r.id),el('span',r.title))
    return b
  }
  for(const t of run.threads){
    const row=el('div','','threadRow')
    const end=run.byId.get(t.payoff)
    row.append(el('b',t.name),entry('埋下',run.byId.get(t.setup)))
    if(!end)row.append(el('span','待回收','warm'))
    else{
      row.append(entry('回收',end))
      const impact=el('div',t.impact,'effectCell')
      if(end.children.length){
        const later=el('details')
        later.append(el('summary','后文直接引用 '+end.children.length+' 次'))
        for(const id of end.children)later.append(entry('后续',run.byId.get(id)))
        impact.append(later)
      }else impact.append(el('small','暂无后文直接引用','warm'))
      row.append(impact)
    }
    target.append(row)
  }
}
