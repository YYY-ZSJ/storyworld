// 后台线程拥有独立的 Wasm 实例。关闭窗口会终止尚未开始的试演。
function auditWorker() {
  self.onmessage=({data:{binary,source,ids}})=>{
    const engine=createWorld(Uint8Array.from(atob(binary),c=>c.charCodeAt(0)))
    engine.startAudit(source)
    let batch=[], last=performance.now()
    for (const id of ids) {
      batch.push([id,...engine.auditOne(id)])
      if (performance.now()-last>45) {
        self.postMessage(batch)
        batch=[]
        last=performance.now()
      }
    }
    if (batch.length) self.postMessage(batch)
    engine.endAudit()
    self.close()
  }
}

function audit() {
  const dialog=$('audit'), results=$('findings')
  const source=books[current], ids=[...base.plan.keys()]
  const groups=['发生冲突','后续改变','过程改变','仅终态改变','未见影响']
  const rows=groups.map(()=>[])
  let index=0, category=0, worker, frame
  const buttons=groups.map((label,i)=>btn(label,()=>{category=i;list()}))
  $('groups').replaceChildren(...buttons)

  function list() {
    buttons.forEach((b,i)=>b.classList.toggle('on',i===category))
    results.replaceChildren(...rows[category])
    results.scrollTop=0
  }

  function show(batch) {
    if (!dialog.open) return
    for (const [id,key,message] of batch) {
      const i=groups.indexOf(key), entry=base.plan.get(id)
      const row=btn('',()=>{
        dialog.close()
        omit.clear()
        removeEvent(id)
      })
      row.append(el('b',id+' · '+entry.title),el('span',message))
      rows[i].push(row)
      if (i===category) results.append(row)
      index++
    }
    buttons.forEach((b,i)=>b.textContent=groups[i]+' '+rows[i].length)
    $('progress').textContent=(index===ids.length?'已完成 ':'正在试删 ')+index+' / '+ids.length
    if (index===ids.length && !results.childElementCount) {
      category=rows.findIndex(group=>group.length)
      list()
    }
  }

  // 部分本地浏览器禁用 Worker，此时每一帧只计算一小批。
  function fallback(){
    worker?.terminate()
    worker=null
    simulate.startAudit(source)
    function tick(){
      if (!dialog.open) return
      const end=performance.now()+12, batch=[]
      do {
        const id=ids[index+batch.length]
        batch.push([id,...simulate.auditOne(id)])
      } while (index+batch.length<ids.length && performance.now()<end)
      show(batch)
      if (index<ids.length) frame=requestAnimationFrame(tick)
      else simulate.endAudit()
    }
    frame=requestAnimationFrame(tick)
  }

  $('progress').textContent='准备试删'
  list()
  dialog.showModal()
  const url=URL.createObjectURL(new Blob([createWorld.toString(),'\n(',auditWorker.toString(),')()'],{type:'text/javascript'}))
  dialog.onclose=()=>{
    worker?.terminate()
    cancelAnimationFrame(frame)
    simulate.endAudit()
    URL.revokeObjectURL(url)
  }
  try{
    worker=new Worker(url)
    worker.onmessage=e=>show(e.data)
    worker.onerror=e=>{
      e.preventDefault()
      if (dialog.open && index<ids.length) fallback()
    }
    worker.postMessage({binary,source,ids})
  }catch{fallback()}
}
$('auditStart').onclick=audit
$('auditClose').onclick=()=>$('audit').close()
