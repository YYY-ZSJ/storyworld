// 只拟写指令。时序、同场、资格和消耗一律交回 Rust 核验。
const numberFields=['属性','性格','关系','资源','人口','公款','库存','势力','单价','缺口']
function conditionFor(key,value){
  const [kind,a,,b]=key.split(' ')
  const field=key.replace(' → ',' ')
  if(numberFields.includes(kind))return '当 '+field+' = '+value
  switch(kind){
    case '状态':case '真相':return '当 '+key+' '+value
    case '知情':case '技术':return value==='已记录'?'当 '+key:null
    case '物品':return value==='已耗尽'?null:'当 持有 '+a+' '+value
    case '亲子':return '当 '+field
    case '婚姻':return value==='在婚'?'当 婚姻 '+a+' '+b:null
    case '伏笔':return '当 '+(value==='待回收'?'伏笔 ':'已回收 ')+a
    case '路况':return '当 '+field+' '+value.split(' ')[0]
    case '猜想':return '当 '+(value==='已排除'?'已排除 ':'猜测 ')+key.slice(3)
    case '认知':return '当 '+(value.startsWith('查实')?'查实 ':'认定 ')+key.slice(3)+' '+value.split(' · ')[1]
    default:return null
  }
}

function proposals(now){
  const groups=new Map()
  const add=(kind,line)=>{
    if(!line)return
    if(!groups.has(kind))groups.set(kind,[])
    groups.get(kind).push([line,line])
  }
  for(const [key,value] of now){
    if(!visibleAt(key,now))continue
    const [type,a,,b]=key.split(' ')
    add('核对当前条件',conditionFor(key,value))
    if(type==='位置' && !['未登场','已退场','已离世'].includes(value)){
      add('人物在场','参与 '+a)
      if(!value.includes(' → ')&&value!=='未限定地点')add('人物在场','在 '+value+' '+a)
      add('消息与认知','得知 '+a+' 【事项】')
      add('消息与认知','听说 '+a+' 【主题】 【说法】')
      add('安排叙述','叙述 【顺序】 '+a+' 【给读者看的段落】')
    }
    if(numberFields.includes(type)&&type!=='缺口'){
      add('改变数值','改变 '+key.replace(' → ',' ')+' 1')
    }
    if(type==='状态')add('切换状态','设置 '+a+' 【新值】')
    if(type==='能力')add('施展能力','施展 '+key.slice(3))
    if(type==='知情'&&value==='已记录')add('消息与认知','忘记 '+key.slice(3))
    if(type==='物品'&&value!=='已耗尽'){
      add('物品','移交 '+a+' '+value+' 【接收者】')
      add('物品','用尽 '+a+' '+value)
    }
    if(type==='路况'){
      add('路况与贸易',(value.startsWith('封闭')?'开路 ':'封路 ')+a+' '+b)
      add('路况与贸易','贸易 '+a+' '+b+' 【货物】 【数量】')
    }
    if(type==='伏笔'&&value==='待回收')add('伏笔','回收 '+a)
  }
  add('伏笔','伏笔 【名称】')
  add('安排叙述','叙述 【顺序】 全知 【给读者看的段落】')
  add('安排叙述','照应 【先前的叙述序号】')
  return groups
}

function setupLines(){
  const enabled=$('briefView').value==='作者' && !omit.size
  $('lineHelp').hidden=!enabled
  if(!enabled){$('lineHelp').open=false;return}
  if(!$('lineHelp').open)return
  const groups=proposals(stateAt(run,scene()?.index??-1))
  const kind=$('lineType'), target=$('lineTarget'), edit=$('lineEdit')
  optionsFor(kind,[...groups.keys()].map(x=>[x,x]))
  target.onchange=()=>{
    edit.value=target.value
    edit.oninput()
  }
  kind.onchange=()=>{
    optionsFor(target,groups.get(kind.value))
    target.onchange()
  }
  edit.oninput=()=>$('insertLine').disabled=!edit.value.trim()||/[【】]/.test(edit.value)
  kind.onchange()
}
$('lineHelp').ontoggle=setupLines
$('insertLine').onclick=()=>{
  const area=$('addition'), line=$('lineEdit').value.trim()
  if(!area.value.trim())fillTemplate()
  const rows=area.value.split('\n')
  const start=rows.findLastIndex(x=>x.trim()==='```世界')
  let end=rows.findIndex((x,i)=>i>start&&x.trim()==='```')
  if(end<0)end=rows.length
  if(rows.slice(Math.max(0,start),end).some(s=>s.trim()===line)){
    $('lineStatus').textContent='这一行已经存在。'
    return
  }
  rows.splice(end,0,line)
  area.value=rows.join('\n')
  updateAddition()
  const stop=rows.slice(0,end+1).join('\n').length
  area.focus()
  area.setSelectionRange(stop-line.length,stop)
  area.scrollTop=area.scrollHeight
  $('lineStatus').textContent='已加入当前草稿，请校验全书。'
}
