const priorVersions=new Map()
let comparison=null

function refreshRegression(){
  const sources=[]
  if(omit.size)sources.push(['base','试删前'])
  if(priorVersions.has(current))sources.push(['previous',priorVersions.get(current).label])
  if(originals.has(current))sources.push(['original','另开试稿前'])
  const selector=$('baseline')
  optionsFor(selector,sources)
  selector.disabled=!sources.length
  if(sources.length)selector.value=sources[0][0]
  renderComparison()
}
function renderComparison(){
  const old={
    base, previous:priorVersions.get(current)?.run, original:originals.get(current)?.run
  }[$('baseline').value]
  const box=$('regressionDetail')
  const summary=$('regressionSummary')
  box.replaceChildren()
  comparison=old?compareRuns(old,run,{serial:$('compareSerial').checked}):null
  $('saveReport').disabled=!comparison
  if(!comparison){
    summary.textContent='选择旧稿文件，或试删一件事，查看后续影响。'
    return
  }
  summary.textContent=summaryOf(comparison)
  const {errors,events,states,pending}=comparison
  for(const error of errors)box.append(el('p',error,'warm'))
  if(errors.length)return
  for(const {id,fields,line,originalLine} of events){
    const source=line?' · 第 '+line+' 行':originalLine?' · 原稿第 '+originalLine+' 行':''
    const label=id+source+'　'+fields.join('、')
    box.append(run.byId.has(id)?btn(label,()=>goEvent(id),'pill'):el('p',label))
  }
  if(states.length)box.append(el('strong','终态变化'))
  for(const s of states)box.append(el('p',s.key+'　'+(s.before??'无')+' → '+(s.after??'无')))
  for(const thread of pending)box.append(el('p',thread))
}
$('loadBase').onclick=()=>$('baseFile').click()
$('baseFile').onchange=async e=>{
  const file=e.target.files[0]
  if(!file)return
  e.target.value=''
  const index=current
  const source=await file.text()
  priorVersions.set(index,{label:file.name,run:simulate(source)})
  if(current!==index)return
  refreshRegression()
  $('baseline').value='previous'
  renderComparison()
}
$('baseline').onchange=renderComparison
$('compareSerial').onchange=renderComparison
$('saveReport').onclick=()=>download(JSON.stringify({...comparison,omit:[...omit]},null,2),base.title+'·剧情回归','.json')
