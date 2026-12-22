// 会话恢复仅在作者勾选后启用，且按页面地址隔离。
const draftKey='storyworld:drafts:'+location.pathname
const changedBooks=new Set()
const savedAdditions=new Map()
let savedSource=''
function unsavedEditor(){
  return $('editor').open && $('source').value!==savedSource
}
function warnOnClose(e){
  e.preventDefault()
  e.returnValue=true
}
function updateDrafts(){
  const pending=new Set(changedBooks)
  for(const [i,text] of writingDrafts)
    if(text && savedAdditions.get(i)!==text)pending.add(i)
  const source=unsavedEditor()?$('source').value:null
  const dirty=pending.size || source!==null
  if(dirty)window.addEventListener('beforeunload',warnOnClose)
  else window.removeEventListener('beforeunload',warnOnClose)
  $('draftStatus').textContent=dirty?'有未导出内容。':''
  $('save').textContent=changedBooks.has(current)?'导出 *':'导出'
  if(!$('recover').checked)return
  try{
    const drafts=[...pending].map(i=>({book:books[i],changed:changedBooks.has(i),addition:writingDrafts.get(i)||''}))
    sessionStorage.setItem(draftKey,JSON.stringify({drafts,source}))
    if(dirty)$('draftStatus').textContent+='已暂存，关闭标签页前请导出。'
  }catch{
    $('draftStatus').textContent='浏览器无法暂存最新修改，请立即导出。'
  }
}
function restoreDrafts(){
  let data
  try{data=JSON.parse(sessionStorage.getItem(draftKey))}catch{return}
  if(!data)return
  $('recover').checked=true
  for(const {book,changed,addition} of data.drafts){
    const i=books.indexOf(book)
    if(i===-1 || changed || writingDrafts.has(i))addBook(book,null,' · 恢复稿')
    else setBook(i)
    if(changed)changedBooks.add(current)
    if(addition){
      writingDrafts.set(current,addition)
      $('addition').value=addition
      openPanel('studio')
    }
  }
  if(data.source!==null){
    editor(data.source,true)
    savedSource=null
  }
  updateDrafts()
}
$('recover').onchange=()=>{
  if(!$('recover').checked){
    try{sessionStorage.removeItem(draftKey)}catch{
      $('draftStatus').textContent='未能清除会话暂存，请关闭标签页。'
      return
    }
  }
  updateDrafts()
}
$('source').oninput=updateDrafts
$('editor').oncancel=e=>{
  if(unsavedEditor() && !confirm('放弃未导出的编辑内容？'))e.preventDefault()
}
$('editor').onclose=updateDrafts
