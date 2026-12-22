// 每支家族从已登记的最早一代起算。配偶同排，子女往下一排。
// 有冲突的分支保留亲属事实，不强行指定代数。
export function familyTree(state){
  const links=new Map(),parents=new Map(),children=new Map(),couples=[],items=new Map()
  function add(table,person,value){
    if(!table.has(person))table.set(person,[])
    table.get(person).push(value)
  }
  for(const [key,value] of state){
    const [kind,a,,b]=key.split(' ')
    if(kind==='物品')add(items,value,a)
    if(kind==='亲子'){
      add(parents,b,a)
      add(children,a,b)
      add(links,a,[b,1])
      add(links,b,[a,-1])
    }
    if(kind==='婚姻'){
      couples.push(a+' 与 '+b+' · '+value)
      add(links,a,[b,0])
      add(links,b,[a,0])
    }
  }
  const ranks=new Map()
  for(const person of links.keys()){
    if(ranks.has(person))continue
    const queue=[person]
    ranks.set(person,0)
    let lowest=0,consistent=true
    for(let i=0;i<queue.length;i++){
      const name=queue[i]
      for(const [other,step] of links.get(name)){
        const rank=ranks.get(name)+step
        if(ranks.has(other)){
          if(ranks.get(other)!==rank)consistent=false
        }else{
          lowest=Math.min(lowest,rank)
          ranks.set(other,rank)
          queue.push(other)
        }
      }
    }
    for(const name of queue)ranks.set(name,consistent?ranks.get(name)-lowest+1:0)
  }
  return {parents,children,couples,items,ranks}
}
