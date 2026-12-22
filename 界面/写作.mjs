const writingDrafts=new Map()
const originals=new Map()
const draftExample=()=>{
  const key='# 试写 '+selected+' '
  return books[current].split(/\r?\n/).filter(line=>line.startsWith(key)).map(line=>line.slice(key.length)).join('\n')
}
let checkedChapter=null

function clearReview(){
  checkedChapter=null
  $('accept').disabled=true
  $('verdict').className=''
  $('verdict').textContent=''
}
function updateAddition(){
  writingDrafts.set(current,$('addition').value)
  updateDrafts()
  clearReview()
  $('saveExtra').disabled=!$('addition').value.trim()
  $('insertTemplate').disabled=Boolean($('addition').value)
  $('twist').disabled=$('insertTemplate').disabled
}
function drawStudio(){
  updateAddition()
  const view=$('briefView').value
  const order=run.pages[readIndex]?.order||'0'
  const cue=view==='读者'?'只到「叙事视角」里读过的第 '+(run.pages.length?readIndex+1:0)+' 节。':
    view==='作者'?'含作者真相和已安排的在途事件。交给单一角色写作时请切换为人物资料。':'只含本人的个人记录，隐去作者真相、其他人的内心和未来。'
  $('briefHint').textContent=cue
  $('copyStatus').textContent=''
  try{
    const point=view==='读者'?{readTo:order}:{at:selected||''}
    const text=$('briefSize').value==='short'
      ?simulate.context(books[current],{view,omit,...point})
      :simulate.brief(books[current],omit,selected||'',view,order)
    $('brief').value=text
    $('briefHint').textContent=[...text].length+' 字 · '+cue
    $('copyBrief').disabled=false
    $('saveBrief').disabled=false
  }catch(e){
    $('brief').value=e.message
    $('copyBrief').disabled=true
    $('saveBrief').disabled=true
  }
  $('review').disabled=Boolean(omit.size)
  $('lineStatus').textContent=''
  setupLines()
  $('twist').hidden=Boolean(omit.size) || !draftExample()
  $('branchHint').replaceChildren()
  if(omit.size){
    $('branchHint').append('资料反映当前试删分支。校验新幕使用原稿。',btn('还原后校验',()=>{
      const id=selected
      omit.clear()
      replay()
      if(id && !base.byId.has(id)){
        $('verdict').textContent='原稿没有这个事件，请重新选定截点。'
        return
      }
      choose(id)
      if($('addition').value.trim())reviewAddition()
    },'pill'))
  }
}
function reviewAddition(){
  clearReview()
  try{
    const chapter=simulate.review(books[current],$('addition').value,selected||'',$('serial').checked)
    checkedChapter=chapter
    $('verdict').textContent=chapter.summary
    $('accept').disabled=false
  }catch(e){
    $('verdict').textContent=e.message
    $('verdict').className='warm'
  }
}
$('briefView').onchange=drawStudio
$('briefSize').onchange=drawStudio
$('copyBrief').onclick=async()=>{
  try{
    await navigator.clipboard.writeText($('brief').value)
    $('copyStatus').textContent='已复制，可以粘贴到对话中。'
  }catch{
    $('brief').focus();$('brief').select()
    $('copyStatus').textContent='资料已选中，可按 Ctrl+C 复制。'
  }
}
$('saveBrief').onclick=()=>download($('brief').value,base.title+'·'+$('briefView').value+'写作资料','.md')
$('addition').oninput=updateAddition
$('saveExtra').onclick=()=>{
  download($('addition').value,base.title+'·新一幕')
  savedAdditions.set(current,$('addition').value)
  updateDrafts()
}
$('serial').onchange=clearReview
$('twist').onclick=()=>{
  $('addition').value=draftExample()
  updateAddition()
  $('addition').focus()
}
$('insertTemplate').onclick=fillTemplate
function fillTemplate(){
  const n=BigInt(scene()?.time||0)+1n
  let id='新一幕',serial=1
  while(base.plan.has(id))id='新一幕'+(++serial)
  const who=$('briefView').value
  const person=['读者','作者'].includes(who)?scene()?.actor:who
  const depends=selected && !selected.startsWith('@') ? '需要 '+selected+'\n':''
  const present=person && !['已退场','已离世','未登场'].includes(stateAt(run,scene()?.index??-1).get('位置 '+person))?'参与 '+person+'\n':''
  $('addition').value='## 新一幕\n\n在这里写正文。\n\n```世界\n事件 '+n+' '+id+' 写下这件事的标题\n'+depends+present+'```'
  updateAddition()
  $('addition').focus()
  const sample='在这里写正文。'
  const start=$('addition').value.indexOf(sample)
  $('addition').setSelectionRange(start,start+sample.length)
}
$('review').onclick=reviewAddition
$('accept').onclick=()=>{
  if(!checkedChapter)return
  const candidate=checkedChapter
  originals.set(books.length,{index:current,run:base})
  writingDrafts.delete(current)
  changedBooks.add(books.length)
  addBook(candidate.source,null,' · 试稿 '+originals.size)
  updateDrafts()
  choose(candidate.first)
}
