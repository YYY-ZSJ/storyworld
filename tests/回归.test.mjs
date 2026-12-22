import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { spawnSync } from 'node:child_process'
import { createWorld, compareRuns } from '../界面/运行.mjs'

const file=name=>fileURLToPath(new URL('../'+name,import.meta.url))
const read=name=>fs.readFileSync(file(name),'utf8')
const wasm=fs.readFileSync(file('发行/storyworld_core.wasm'))
const simulate=createWorld(wasm)
const source='世界 雨夜\n状态 天气 晴\n事件 1 天黑\n设置 天气 雨\n事件 2 天亮\n设置 天气 晴'
const original=simulate(source)
const change=text=>compareRuns(original,simulate(text))

test('按编号对齐，插入空行和独立事件都不把后续条目误报成改稿',()=>{
  assert.deepEqual(original.issues,[])
  assert.deepEqual(change('\n'+source).events,[])
  const added=change(source.replace('事件 1','事件 0 关门\n事件 1'))
  assert.deepEqual(added.events,[{id:'关门',line:3,fields:['新增']}])
  const order='世界 旅店\n事件 1 关门\n事件 1 熄灯'
  assert.deepEqual(compareRuns(simulate(order),simulate(order.replace('关门','熄灯').replace(/熄灯$/,'关门'))).events
    .map(e=>e.fields),[['先后顺序'],['先后顺序']])
})

test('覆盖后终态相同也报告经过。删除和新增记录分别指向旧稿与新稿',()=>{
  const report=change(source.replace('天气 雨','天气 雪'))
  assert.deepEqual(report.states,[])
  assert.deepEqual(report.events.map(e=>e.id),['天黑','天亮'])
  assert.match(report.events[0].fields.join(''),/天气.*晴 → 雨.*晴 → 雪/)
  assert.match(report.events[1].fields.join(''),/天气.*雨 → 晴.*雪 → 晴/)
  const renamed=change(source.replace('天黑','入夜'))
  assert.equal(renamed.events.find(e=>e.id==='天黑').originalLine,3)
  assert.equal(renamed.events.find(e=>e.id==='入夜').line,3)
  const final=change(source.replace('设置 天气 晴','设置 天气 雪'))
  assert.deepEqual(final.states,[{key:'状态 天气',before:'晴',after:'雪'}])
})

test('剧情中断时不推断后文删除。连载仅豁免待回收项',()=>{
  const problem=simulate(source.replace('设置 天气 雨','当 状态 天气 雨'))
  for(const [a,b] of [[original,problem],[problem,original]]){
    const report=compareRuns(a,b,{serial:true})
    assert.match(report.errors.join(''),/天黑/)
    assert.deepEqual(report.events,[])
    assert.deepEqual(report.states,[])
  }
  const serial=simulate(source+'\n伏笔 伞')
  assert.match(compareRuns(original,serial).errors.join(''),/伞/)
  const report=compareRuns(original,serial,{serial:true})
  assert.deepEqual(report.errors,[])
  assert.match(report.pending.join(''),/伞/)
})

test('真实示例中会定位改口的人、判断依据和后续变化',()=>{
  const tide=read('示例/潮钟.md')
  const report=compareRuns(simulate(tide),simulate(tide,['留底']))
  assert.deepEqual(report.errors,[])
  const decision=report.events.find(e=>e.id==='迎汛')
  assert.match(decision.fields.join(''),/选择 搭棚 → 张帆/)
  assert.ok(decision.fields.includes('判断依据'))
  assert.ok(report.states.length>0)
})

test('命令行支持 JSON，区分一致、差异和无效输入，保留两份原文件',t=>{
  const folder=fs.mkdtempSync(path.join(os.tmpdir(),'storyworld-test-'))
  const paths=['原稿.world','改稿.world'].map(name=>path.join(folder,name))
  t.after(()=>{for(const f of paths)if(fs.existsSync(f))fs.unlinkSync(f);fs.rmdirSync(folder)})
  fs.writeFileSync(paths[0],source)
  function run(text,...options){
    fs.writeFileSync(paths[1],text)
    const out=spawnSync(process.execPath,[file('回归.mjs'),...paths,'--json',...options],{encoding:'utf8'})
    assert.equal(out.stderr,'')
    assert.equal(fs.readFileSync(paths[1],'utf8'),text)
    return [out.status,JSON.parse(out.stdout)]
  }
  assert.equal(run(source)[0],0)
  const [status,diff]=run(source+'\n伏笔 伞','--serial')
  assert.equal(status,1)
  assert.equal(diff.pending.length,1)
  assert.equal(run('无效稿件')[0],2)
  assert.equal(fs.readFileSync(paths[0],'utf8'),source)
})

test('通用网页只嵌入仓库的五部示例和当前 Wasm',()=>{
  const html=read('发行/小说世界引擎.html')
  const books=JSON.parse(html.match(/^const books = (.+)$/m)[1])
  assert.deepEqual(books,['潮钟.md','雾港.md','远星站.world','渡口.world','停战.md'].map(name=>read('示例/'+name)))
  assert.equal(html.match(/^const binary = '(.+)'$/m)[1],wasm.toString('base64'))
})
