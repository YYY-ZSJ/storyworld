function revealed() {
  const clues=new Map()
  for (const page of run.pages.slice(0,readIndex+1)){
    for (const {topic,value} of page.reveals){
      if(!clues.has(topic))clues.set(topic,[])
      clues.get(topic).push({value,pov:page.pov,order:page.order})
    }
  }
  return clues
}

function readerPage(page,box,notes){
  if(!page){
    box.append(el('h2','尚未安排读者段落'),el('p','在事件下写「叙述 1 全知 读者将看见的内容」。'))
    return
  }
  box.append(el('small','第 '+(readIndex+1)+' 节　·　'+page.pov+' 视角'),el('p',page.text,'bookLine'))
  for(const link of page.echoes){
    const earlier=run.pages.findIndex(p=>p.order===link.order)
    if(earlier>=0)box.append(btn('↶ 回看第 '+(earlier+1)+' 节'+(link.topic?' · '+link.topic:''),()=>{
      readIndex=earlier
      drawReading()
    },'pill'))
  }
  notes.append(el('h2','读者已读到的线索'))
  const facts=revealed()
  for(const [topic,history] of facts){
    notes.append(el('h3',topic))
    for (const fact of history)notes.append(el('p',fact.pov+'　'+fact.value,'clue'))
  }
  if(!facts.size)notes.append(el('p','这时还没有标出的线索。','note'))
}
function authorPage(now,box,notes){
  const clues=revealed()
  const inView=run.pages[readIndex]
  if(inView){
    box.append(btn('第 '+(readIndex+1)+' 节发生在时刻 '+run.byId.get(inView.id).time+' · 前往这件事',()=>goEvent(inView.id),'pill'))
  }
  const topics=new Set()
  for(const key of now.keys()){
    if(key.startsWith('真相 '))topics.add(key.slice(3))
    if(key.startsWith('认知 '))topics.add(key.split(' ')[2])
  }
  box.append(el('h2','实际发生与人物认知'),el('p','上面的故事时刻控制人物经历，阅读进度单独控制读者知道什么。','note'))
  for(const name of topics){
    const cluesNow=el('dl')
    box.append(el('h3',name),cluesNow)
    cluesNow.append(pair('世界真相',now.get('真相 '+name)||'尚未确定',true))
    for(const p of persons(now)){
      const v=now.get('认知 '+p+' '+name)
      if(v)cluesNow.append(pair(p,v))
    }
    cluesNow.append(pair('读者最近读到',clues.get(name)?.at(-1)?.value||'尚未揭示'))
  }
  if(!topics.size)box.append(el('p','目前没有单独标注的真相或传闻。可以切换到人物，查看他的知情和猜测。','note'))
  notes.append(el('h2','叙述顺序'))
  for(const [i,p] of run.pages.entries()){
    const b=btn('',()=>{
      readIndex=i
      choose(p.id)
    },'readingItem'+(i===readIndex?' here':''))
    b.append(el('small','第 '+(i+1)+' 节 · 故事时刻 '+run.byId.get(p.id).time+' · '+p.pov),el('span',p.text))
    notes.append(b)
  }
  if(!run.pages.length)notes.append(el('p','本作尚未用「叙述」标记读者段落。','note'))
}
function characterPage(name,now,box,notes){
  box.append(el('h2',name+' · 此刻的经历'))
  notes.append(el('h2','个人记录'))
  const position=now.get('位置 '+name)
  if(['未登场','已离世','已退场'].includes(position)){
    box.append(el('p',name+position+'。请移动时间轴。'))
    return
  }
  // 与命令行共用 Rust 的人物资料筛选，不传入全知事件标题。
  const brief=simulate.brief(books[current],omit,selected||'',name)
  const personal=brief.split('\n').filter(s=>s.startsWith('- '))
  const privateClaims=personal.filter(s=>/^- (认知|知情|猜想) /.test(s))
  for(const line of privateClaims)box.append(el('p',line.slice(2),'clue'))
  for(const line of personal)if(!privateClaims.includes(line))notes.append(el('p',line.slice(2),'clue'))
  if(!privateClaims.length)box.append(el('p','还没有这位人物的知情或猜测记录。','note'))
}

function drawReading(){
  const box=$('pageText'), notes=$('readerKnows')
  box.replaceChildren()
  notes.replaceChildren()
  const lens=$('lens').value
  const showPages=['读者','作者'].includes(lens)&&run.pages.length>0
  for(const id of ['readPrev','readNext','readRange','readPos'])$(id).hidden=!showPages
  $('readPrev').disabled=readIndex===0
  $('readNext').disabled=readIndex>=run.pages.length-1
  $('readPos').textContent=(readIndex+1)+' / '+run.pages.length
  $('readRange').max=Math.max(0,run.pages.length-1)
  $('readRange').value=readIndex
  if(lens==='读者') readerPage(run.pages[readIndex],box,notes)
  else {
    const now=stateAt(run,scene()?.index??-1)
    if(lens==='作者')authorPage(now,box,notes)
    else characterPage(lens,now,box,notes)
  }
}

$('lens').onchange=syncPanel
$('readPrev').onclick=()=>{readIndex--;drawReading()}
$('readNext').onclick=()=>{readIndex++;drawReading()}
$('readRange').oninput=()=>{readIndex=Number($('readRange').value);drawReading()}
