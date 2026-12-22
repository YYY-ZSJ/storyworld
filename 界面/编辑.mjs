let isNew = false

// 行号来自 Rust。展示围栏前的文字时只生成文本节点。
function excerptIndex(source) {
  const result = new Map()
  if (!source.includes('```世界')) return result
  const lines = source.split(/\r?\n/)
  let start = 0, before = null
  for (const [i,line] of lines.entries()) {
    if (line.trim()==='```世界') before=lines.slice(start,i).join('\n').trim()
    else if (line.trim()==='```') {before=null;start=i+1}
    else if (before) result.set(i+1,before)
  }
  return result
}
function addBook(src,result,suffix="") {
  books.push(src)
  const option=new Option('新作品',String(books.length-1))
  option.dataset.suffix=suffix
  $('book').add(option)
  setBook(books.length-1,result)
}
function editor(src, fresh, line=1) {
  isNew=fresh
  $('error').textContent=''
  $('source').value=src
  savedSource=$('source').value
  $('editor').showModal()
  $('source').focus()
  const area=$('source')
  const lines=area.value.split('\n')
  const at=line===1 ? 0 : lines.slice(0,line-1).join('\n').length+1
  area.setSelectionRange(at,at+(line===1 ? 0 : lines[line-1].length))
  area.scrollTop=Math.max(0,(line-3)*parseFloat(getComputedStyle(area).lineHeight))
}
const blank = "世界 未命名的世界\n地点 小镇\n地点 山口\n路线 小镇 山口 2\n人物 旅人 小镇\n性格 旅人 勇气 0\n资源 口粮 2\n状态 去向 未定\n\n事件 0 邀约 旅人收到朋友的信\n在 小镇 旅人\n改变 性格 旅人 勇气 1\n\n抉择 1 启程 旅人 他决定今天出门吗\n在 小镇 旅人\n方案 动身\n当 性格 旅人 勇气 >= 1\n当 资源 口粮 >= 2\n改变 资源 口粮 -2\n设置 去向 山口\n出发 旅人 山口\n方案 留下\n设置 去向 小镇\n结局 启程"
$('new').onclick=()=>editor(blank,true)
$('edit').onclick=()=>editor(books[current],false)
$('open').onclick=()=>$('file').click()
$('file').onchange=async e=>{
  const file=e.target.files[0]
  if(!file)return
  const text=await file.text()
  e.target.value=''
  const result=simulate(text)
  if(!result.plan.size){
    editor(text,true)
    $('error').textContent=result.issues.join('　')
  }else addBook(text,result)
}
$('save').onclick=()=>{
  download(books[current],base.title)
  changedBooks.delete(current)
  updateDrafts()
}
$('draft').onclick=()=>{
  savedSource=$('source').value
  download(savedSource,'世界草稿')
  updateDrafts()
}
function download(source,title,ext=source.includes('```世界')?'.md':'.world'){
  const a=el('a')
  const url=URL.createObjectURL(new Blob([source],{type:'text/plain;charset=utf-8'}))
  a.href=url
  a.download=title.replace(/[^\p{L}\p{N} _-]/gu,'_')+ext
  a.click()
  setTimeout(()=>URL.revokeObjectURL(url),1000)
}
$('cancel').onclick=()=>{
  if(!unsavedEditor() || confirm('放弃未导出的编辑内容？'))$('editor').close()
}
$('apply').onclick=()=>{
  const text=$('source').value
  const result=simulate(text)
  if(!result.plan.size){
    $('error').textContent=result.issues.join('　')
    return
  }
  $('editor').close()
  if(isNew){
    changedBooks.add(books.length)
    addBook(text,result)
  }else if(books[current]!==text){
    priorVersions.set(current,{label:'本次编辑前',run:base})
    changedBooks.add(current)
    books[current]=text
    setBook(current,result)
  }
  updateDrafts()
}
