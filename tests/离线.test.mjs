import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { spawnSync } from 'node:child_process'
import { familyTree } from '../界面/家谱.mjs'
import { createWorld,stateAt } from '../界面/运行.mjs'

const file=name=>fileURLToPath(new URL('../'+name,import.meta.url))
const exe=file('发行/'+(process.platform==='win32'?'storyworld.exe':'storyworld'))
const wasm=fs.readFileSync(file('发行/storyworld_core.wasm'))
const sim=createWorld(wasm)
const tide=fs.readFileSync(file('示例/潮钟.md'),'utf8')
const clock=sim(tide)
const cli=(input,...args)=>spawnSync(exe,['-',...args],{encoding:'utf8',input})
const native={skip:!fs.existsSync(exe)}

test('连载读者的精简和完整资料共享阅读截止点，正式合卷仍拒绝空缺',native,()=>{
  const story=sim.review(tide,'事件 33 下雪\n伏笔 空碗','入学',true).source
  const full=sim.brief(story,[],'','读者',10)
  const compact=sim.context(story,{view:'读者',readTo:10})
  for(const output of [full,compact]){
    assert.match(output,/收了上游的钱/)
    assert.doesNotMatch(output,/铜燕子|空碗/)
  }
  const report=cli(story,'--brief','读者','--read-to','10')
  assert.equal(report.status,0,report.stderr)
  assert.equal(report.stdout,full)
  assert.equal(cli(story,'--check','--serial').status,0)
  assert.notEqual(cli(story,'--check').status,0)
})

test('能区分需要、读状态、覆盖值与人物选择，逐笔审查会报告中途变化',()=>{
  const src='世界 试读\n人物 甲\n状态 天气 晴\n事件 1 下雨\n设置 天气 雨\n事件 2 阴天\n设置 天气 阴\n事件 3 出门\n需要 下雨\n当 状态 天气 阴\n抉择 4 去向 甲\n方案 等待\n当 状态 天气 晴\n方案 出发'
  const r=sim(src)
  assert.deepEqual(r.issues,[])
  assert.equal(r.byId.get('出门').evidence.get('下雨'),'必要前因')
  assert.equal(r.byId.get('出门').evidence.get('阴天'),'状态来源')
  assert.equal(r.byId.get('阴天').evidence.get('下雨'),'状态覆盖')
  assert.equal(r.byId.get('去向').evidence.get('阴天'),'决策依据')
  sim.startAudit(src.split('事件 3')[0])
  assert.equal(sim.auditOne('下雨')[0],'过程改变')
  sim.endAudit()
})

test('五部独立作品都可按标出的前因试删，读者顺序、线索和原稿互不污染',()=>{
  for(const name of ['潮钟.md','雾港.md','渡口.world','远星站.world','停战.md']){
    const src=fs.readFileSync(file('示例/'+name),'utf8')
    const before=sim(src),id=src.match(/^# 试删 (\S+)/m)[1]
    const after=sim(src,[id])
    assert.deepEqual(before.issues,[],name)
    assert.deepEqual(after.issues,[],name)
    assert.notDeepEqual(stateAt(before),stateAt(after),name)
    assert.ok(before.pages.length>=4)
    for(const run of [before,after]){
      const seen=new Map()
      for(const p of run.pages){
        for(const echo of p.echoes){
          const page=seen.get(echo.order)
          assert.ok(page,name)
          if(echo.topic)assert.ok(page.reveals.some(x=>x.topic===echo.topic))
        }
        seen.set(p.order,p)
      }
      for(const event of run.events) for(const cause of event.parents)assert.ok(run.byId.get(cause).index<event.index)
    }
    assert.deepEqual(sim(src),before)
  }
})

test('关联家庭按共同家长和配偶对齐，特殊亲缘结构保留关系而不硬套代数',()=>{
  const state = new Map([['亲子 祖母 → 父','已记录'],['亲子 父 → 子','已记录'],['亲子 母 → 子','已记录'],['婚姻 父 ↔ 妻','在婚']])
  assert.deepEqual(Object.fromEntries(familyTree(state).ranks),{祖母:1,父:2,母:2,妻:2,子:3})
  state.set('亲子 祖母 → 子','已记录')
  assert.deepEqual([...new Set(familyTree(state).ranks.values())],[0])
})

test('角色、读者和作者取得不同资料，时刻与阅读顺序独立',()=>{
  assert.deepEqual(clock.byId.get('迎汛').route,['搭棚','开炉'])
  const rumor=sim.brief(tide,[],'碎窗','贺苇')
  assert.match(rumor,/收了上游的钱/)
  assert.doesNotMatch(rumor,/放出载着孩子的渡船/)
  const author=sim.brief(tide,[],'碎窗','作者')
  assert.match(author,/放出载着孩子的渡船/)
  assert.doesNotMatch(author,/小沚 年龄/)
  const early=sim.brief(tide,[],'入学','读者',10)
  assert.match(early,/收了上游的钱/)
  assert.doesNotMatch(early,/载着孩子|铜燕子/)
  assert.throws(()=>sim.brief(tide,[],'初啼','小沚'),/未登场/)
  assert.match(sim.brief(tide,['留底'],'入学','贺苇'),/听闻 · 收了上游的钱/)
})

test('写作台通过后才生成独立试稿，连载可以保留新伏笔',()=>{
  const id='迎汛'
  const fragment='事件 20 失铜 梦醒了\n改变 资源 炉铜 -2'
  const review=sim.review(tide,fragment,id)
  assert.equal(review.first,'失铜')
  assert.throws(()=>sim.review(tide,'事件 21 次年\n当 资源 炉铜 = 2',id),/炉铜 当前 0/)
  assert.doesNotThrow(()=>sim.review(tide,'事件 20 当夜\n当 资源 炉铜 = 2',id))
  assert.match(review.summary,/开炉.*张帆/)
  assert.equal(sim(review.source).byId.get('@周期/迎汛/21').choice,'张帆')
  assert.equal(sim(tide).byId.get('@周期/迎汛/21').choice,'开炉')
  assert.throws(()=>sim.review(tide,'事件 1 追溯',id),/截点/)
  assert.throws(()=>sim.review(tide,'事件 33 偷看\n叙述 80 小沚 我都知道。\n揭示 开闸缘由',id),/视角越界/)
  assert.throws(()=>sim.review(tide,'事件 33 下雪\n伏笔 空碗','入学'),/未回收/)
  const next=sim.review(tide,'事件 33 下雪\n伏笔 空碗','入学',true)
  assert.match(next.summary,/合卷前须回收/)
  const end=sim.review(next.source,'事件 34 化雪\n回收 空碗\n得知 小沚 家里断粮','下雪')
  assert.deepEqual(sim(end.source).issues,[])
})

test('并存的 Wasm 实例不共享试删缓存，结束后会清空',()=>{
  const other=createWorld(wasm)
  sim.startAudit(tide)
  assert.throws(()=>other.auditOne('留底'),/先载入/)
  other.startAudit('世界 另一部\n事件 1 初见')
  assert.equal(other.auditOne('初见')[0],'未见影响')
  assert.equal(sim.auditOne('留底')[0],'后续改变')
  sim.endAudit()
  assert.throws(()=>sim.auditOne('留底'),/先载入/)
  other.endAudit()
})

test('命令行与网页的资料和逐笔结果一致',native,()=>{
  for(const [view,id,order] of [['贺苇','碎窗'],['作者','迎汛'],['读者','',30]]){
    const output=cli(tide,'--brief',view,...(id?['--at',id]:['--read-to',String(order)]))
    assert.equal(output.status,0,output.stderr)
    assert.equal(output.stdout,sim.brief(tide,[],id,view,order))
  }
  const invalid=cli(tide,'--brief','读者','--at','初啼')
  assert.notEqual(invalid.status,0)
  assert.equal(invalid.stdout,'')
  const ledger=cli(tide,'--threads')
  assert.equal(ledger.status,0,ledger.stderr)
  assert.ok(ledger.stdout.includes(clock.threads[0].impact))
  assert.match(ledger.stdout,/后文直接引用 2 次/)
  const output=cli(tide,'--audit')
  assert.equal(output.status,0,output.stderr)
  sim.startAudit(tide)
  const lines=output.stdout.split(/\r?\n/)
  for(const name of clock.plan.keys()) assert.ok(lines.includes([name,...sim.auditOne(name)].join('\t')),name)
  sim.endAudit()
})

test('合稿只写到标准输出，未通过时不输出合稿',native,t=>{
  const folder=fs.mkdtempSync(path.join(os.tmpdir(),'storyworld-'))
  const fragment=path.join(folder,'下一幕.md')
  t.after(()=>{if(fs.existsSync(fragment))fs.unlinkSync(fragment);fs.rmdirSync(folder)})
  const extra='事件 33 捡起\n伏笔 一角'
  fs.writeFileSync(fragment,extra)
  const args=['--chapter',fragment,'--at','入学','--merged']
  const invalid=cli(tide,...args)
  assert.notEqual(invalid.status,0)
  assert.equal(invalid.stdout,'')
  const valid=cli(tide,...args,'--serial')
  assert.equal(valid.status,0,valid.stderr)
  assert.equal(valid.stdout,sim.review(tide,extra,'入学',true).source)
  assert.equal(fs.readFileSync(fragment,'utf8'),extra)
})

test('精简资料对齐 Rust 和 Wasm，不把未读的事实塞进提示',native,()=>{
  const cases=[
    [{at:'碎窗',view:'贺苇'},['--at','碎窗','--view','贺苇']],
    [{readTo:10,view:'读者'},['--read-to','10','--view','读者']],
    [{at:'',limit:99},['--at','@开场','--limit','99']],
    [{at:'迎汛',since:'碎窗',focus:['开闸','炉铜']},['--at','迎汛','--since','碎窗','--focus','开闸','--focus','炉铜']]
  ]
  for(const [query,args] of cases){
    const report=sim.context(tide,query)
    const exe=cli(tide,'--ai',...args)
    assert.equal(exe.status,0,exe.stderr)
    assert.equal(report,exe.stdout.trimEnd())
    assert.ok([...report].length<=(query.limit??360))
    if(query.view){
      assert.match(report,/收了上游的钱/)
      assert.doesNotMatch(report,/载着孩子|铜燕子/)
    }
  }
  assert.throws(()=>sim.context(tide,{at:'碎窗',view:'小沚'}),/未登场/)
  assert.throws(()=>sim.context(tide,{view:'贺苇 --view 作者'}),/空白/)
  assert.notEqual(sim.context(tide,{at:'迎汛',omit:['留底']}),sim.context(tide,{at:'迎汛'}))
})

test('草稿在本机静默审查，正文直接从输入接入并可暂留新伏笔',native,()=>{
  const story='世界 小船\n事件 1 借伞\n伏笔 雨'
  assert.match(sim.context(story),/雨=待回收/)
  const invalid=cli(story,'--check')
  assert.equal(invalid.status,1)
  assert.equal(invalid.stdout,'')
  assert.match(invalid.stderr,/未回收/)
  assert.equal(cli(story,'--check','--serial').stdout.trim(),'OK')
  assert.equal(cli(tide,'--check').stdout.trim(),'OK')
  const prose='下雪了。\n\n```世界\n事件 33 立冬\n叙述 80 全知\n```'
  const accepted=spawnSync(exe,[file('示例/潮钟.md'),'--chapter','-','--merged'],{encoding:'utf8',input:prose})
  assert.equal(accepted.status,0,accepted.stderr)
  assert.equal(accepted.stdout,sim.review(tide,prose,'入学').source)
  assert.equal(sim(accepted.stdout).pages.at(-1).text,'下雪了。')
})
