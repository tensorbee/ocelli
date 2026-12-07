/* global seriesList, remoteOwner, remotePairs, requestAnimationFrame, structuredClone, remoteNextRpcId, remoteDisplayBusy */
// Synthetic local waveform page control. No measurement, security or trap work.
// Extra real-pan and the approved real-resize observations, pending the page
// and worker resize consumers. No fake ACK, test worker or synthetic view.
import { newRemoteObservationPage } from "./dicomweb.mjs";
import assert from 'node:assert/strict';
import {createServer} from 'node:net';
import { Buffer } from 'node:buffer';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { mkdtemp, readFile, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createHoverReceipt, waveformReadoutOutput } from './waveform-hover-receipts.mjs';
const root = process.env.F265_REPO || fileURLToPath(new URL('../../../../', import.meta.url));
const {longEl, shortEl, startViewer, stopViewer} = await import(pathToFileURL(root + '/tools/bench/src/viewer_work.mjs'));
const {loadPlaywright} = await import(pathToFileURL(root + '/examples/folder-viewer/tests/browser/aspect.mjs'));
const {startSyntheticDicomweb} = await import(pathToFileURL(root + '/examples/folder-viewer/tests/browser/dicomweb.mjs'));
async function freePort() {
  const server = createServer();
  await new Promise((resolve, reject) => {server.once('error', reject); server.listen(0, '127.0.0.1', resolve);});
  const port = server.address().port;
  await new Promise(resolve => server.close(resolve));
  return port;
}
function text(value, nul = false) { return Buffer.from(value.length % 2 ? value + (nul ? '\0' : ' ') : value, 'ascii'); }
function u16(n) { const b = Buffer.alloc(2); b.writeUInt16LE(n); return b; }
function u32(n) { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b; }
function el(g, e, vr, value) { return shortEl(g, e, vr, typeof value === 'string' ? text(value, vr === 'UI') : value); }
function sequence(g, e, items) {
  return longEl(g, e, 'SQ', Buffer.concat(items.map(bytes => {
    const h = Buffer.alloc(8); h.writeUInt16LE(0xfffe); h.writeUInt16LE(0xe000, 2); h.writeUInt32LE(bytes.length, 4);
    return Buffer.concat([h, bytes]);
  })));
}
function file(sop, uid, fields) {
  const meta = Buffer.concat([longEl(2, 1, 'OB', Buffer.from([0, 1])), el(2, 2, 'UI', sop), el(2, 3, 'UI', uid), el(2, 0x10, 'UI', '1.2.840.10008.1.2.1'), el(2, 0x12, 'UI', '2.25.265')]);
  return Buffer.concat([Buffer.alloc(128), Buffer.from('DICM'), el(2, 0, 'UL', u32(meta.length)), meta, el(8, 0x16, 'UI', sop), el(8, 0x18, 'UI', uid), el(0x20, 0xd, 'UI', '2.25.265001'), ...fields]);
}
function waveform(caliper = false, seriesUid = caliper ? "2.25.265005" : "2.25.265002", overflow = false) {
  const channels = ['I', 'II', 'III'].map(label => Buffer.concat([
    el(0x3a, 0x203, 'SH', label), el(0x3a, 0x21a, 'US', u16(16)),
    el(0x3a, 0x210, 'DS', overflow ? '1e38' : caliper ? '0.002' : '0.001'), el(0x3a, 0x212, 'DS', '1'), el(0x3a, 0x213, 'DS', !overflow && caliper ? '-1.5' : '0'),
    sequence(0x3a, 0x211, [el(8, 0x100, 'SH', 'mV')])
  ]));
  // Approved C.10.9 interpretation: stored * sensitivity * correction + baseline.
  // Stored0/500/1000 ->0/.5/1 mV, or0/500/1000 uV on the shared lane scale.
  // With lane height h, group range1000, baseline at lane bottom and
  // h/(1000*1.25) px/uV, the .5mV plateau is at laneTop + .6h.
  const data = Buffer.alloc(501 * 3 * 2);
  for (let i = 0; i < 501; i++) for (let c = 0; c < 3; c++) data.writeInt16LE(overflow ? 32767 : caliper ? (i === 0 ? 1000 : 0) : (i === 0 ? 0 : i === 500 ? 1000 : 500), (i * 3 + c) * 2);
  const group = Buffer.concat([el(0x3a, 5, 'US', u16(3)), el(0x3a, 0x10, 'UL', u32(501)), el(0x3a, 0x1a, 'DS', '500'), el(0x3a, 0x20, 'SH', 'synthetic'), sequence(0x3a, 0x200, channels), el(0x5400, 0x1004, 'US', u16(16)), el(0x5400, 0x1006, 'CS', 'SS'), longEl(0x5400, 0x1010, 'OW', data)]);
  return file('1.2.840.10008.5.1.4.1.1.9.1.2', overflow ? '2.25.265006' : caliper ? '2.25.265004' : '2.25.265003', [el(8, 0x60, 'CS', 'ECG'), el(8, 0x103e, 'LO', caliper ? 'Caliper synthetic' : 'Trace synthetic'), el(0x20, 0xe, 'UI', seriesUid), sequence(0x5400, 0x100, [group])]);
}
function image(index) {
  const data = Buffer.alloc(32); for (let i = 0; i < 32; i += 2) data.writeUInt16LE(128, i);
  return file('1.2.840.10008.5.1.4.1.1.7', '2.25.26501' + index, [el(8, 0x60, 'CS', 'OT'), el(0x20, 0xe, 'UI', '2.25.265010'), el(0x20, 0x13, 'IS', String(index)), el(0x28, 2, 'US', u16(1)), el(0x28, 4, 'CS', 'MONOCHROME2'), el(0x28, 0x10, 'US', u16(4)), el(0x28, 0x11, 'US', u16(4)), el(0x28, 0x100, 'US', u16(16)), el(0x28, 0x101, 'US', u16(16)), el(0x28, 0x102, 'US', u16(15)), el(0x28, 0x103, 'US', u16(0)), el(0x28, 0x1050, 'DS', '127.5'), el(0x28, 0x1051, 'DS', '255'), el(0x28, 0x1056, 'CS', 'LINEAR_EXACT'), longEl(0x7fe0, 0x10, 'OW', data)]);
}
async function waitRemoteView(page,fields){
  await page.waitForFunction(expected=>{
    const message=window.__remoteWFPosts.filter(p=>p.kind==="ecg-view").at(-1);
    const ack=message&&window.__remoteWFDrawn.find(a=>a.id===message.id);
    return Boolean(ack?.ok===true&&ack.drawn===true&&Object.entries(expected).every(([k,v])=>JSON.stringify(message.view[k])===JSON.stringify(v)));
  },fields);
}
async function remoteInk(page,fraction=.6,offset=0,count=3){
  return page.evaluate(({fraction,offset,count})=>{
    const canvas=remotePairs.get(remoteOwner.spawn).canvas,copy=document.createElement("canvas");
    copy.width=canvas.width;copy.height=canvas.height;const ctx=copy.getContext("2d");ctx.drawImage(canvas,0,0);
    // Shared grid colours#7f0000/#3f0000 have zero G/B, distinct from yellow labels and brown baselines.
    const h=canvas.height/count;let blue=0,gridRed=0;
    const all=ctx.getImageData(0,0,canvas.width,canvas.height).data;
    for(let i=0;i<all.length;i+=4){if(all[i+2]>0)blue++;if(all[i]>0&&all[i+1]===0&&all[i+2]===0)gridRed++;}
    const lanes=Array.from({length:count},(_,lane)=>{
      let trace=false;const y=Math.round((lane+fraction)*h+offset);
      const strip=ctx.getImageData(Math.floor(canvas.width*.45),Math.max(0,y-2),Math.max(1,Math.floor(canvas.width*.1)),5).data;
      for(let i=0;i<strip.length;i+=4)if(strip[i+1]>0&&strip[i+1]===strip[i+2]&&strip[i]>=strip[i+1]&&strip[i+3]===255)trace=true;
      return trace;
    });
    return{lanes,blue,gridRed};
  },{fraction,offset,count});
}
async function remoteBox(page){return page.evaluate(()=>{
  const r=remotePairs.get(remoteOwner.spawn).canvas.getBoundingClientRect();return{x:r.x,y:r.y,width:r.width,height:r.height};
});}
// The resize poll binds the success ACK to the actual captured live request.
// The request must be a resize post from the current pair's render worker
// after the baseline count, carrying the current generation, intent, frame,
// DPR and positive integer CSS dims, and the success ACK must carry that
// exact id with the acknowledged device extent equal to what the attached
// canvas actually renders before any C.10.9 pixel is qualified at
// (lane+.6)*h+20*dpr. An older same-owner ACK has a different id and can
// never satisfy the poll, and no pixel is read before the current request
// exists and is acknowledged.
async function waitQualifiedResize(page,fields){
  await page.waitForFunction(({dpr,base,generation,decodeGeneration,intent})=>{
    const owner=remoteOwner,pair=owner&&remotePairs.get(owner.spawn),canvas=pair?.canvas;
    if(!pair||pair!==window.__resizePair||!canvas||owner.frameFailed
      ||owner.renderGeneration!==generation||owner.decodeGeneration!==decodeGeneration||owner.intent!==intent
      ||owner.vp.dom.remoteWrap.hidden||owner.vp.dom.remoteWrap.firstElementChild!==canvas)return false;
    const request=window.__remoteWFPosts.filter(p=>p.worker==="render"&&p.kind==="resize").slice(base)
      .find(p=>p.generation===generation&&p.intent===intent&&p.frame===0&&p.dpr===dpr
        &&Number.isInteger(p.width)&&p.width>0&&Number.isInteger(p.height)&&p.height>0);
    if(!request)return false;
    const ack=window.__remoteWFResizes.find(a=>a.id===request.id);
    if(!ack||ack.ok!==true||ack.drawn!==true||ack.generation!==generation||ack.intent!==intent||ack.frame!==0
      ||!Number.isInteger(ack.deviceWidth)||ack.deviceWidth<=0
      ||!Number.isInteger(ack.deviceHeight)||ack.deviceHeight<=0
      ||canvas.width!==ack.deviceWidth||canvas.height!==ack.deviceHeight)return false;
    window.__resizeRequest=request;
    const copy=document.createElement("canvas");copy.width=canvas.width;copy.height=canvas.height;
    const ctx=copy.getContext("2d");ctx.drawImage(canvas,0,0);const h=canvas.height/3;
    return [0,1,2].every(lane=>{
      const y=Math.round((lane+.6)*h+20*dpr);
      const data=ctx.getImageData(Math.floor(canvas.width*.45),Math.max(0,y-2),Math.max(1,Math.floor(canvas.width*.1)),5).data;
      for(let i=0;i<data.length;i+=4)if(data[i+1]>0&&data[i+1]===data[i+2]&&data[i]>=data[i+1]&&data[i+3]===255)return true;
      return false;
    });
  },fields);
}

async function observeRemoteHover(page, receipt, upstream) {
  const owner = () => page.evaluate(selector => {
    const current = remoteOwner, pair = current && remotePairs.get(current.spawn);
    const { studyUid, seriesUid, instanceUid } = current.identity;
    const { waveform, vp } = current;
    return { uids: [studyUid, seriesUid, instanceUid], viewport: vp.cell, spawn: current.spawn,
      generation: current.renderGeneration, decodeGeneration: current.decodeGeneration, intent: current.intent,
      frame: current.publishedFrame, deviceWidth: waveform.deviceWidth, deviceHeight: waveform.deviceHeight,
      pairCurrent: vp === activeViewport() && !pair.dead && pair.owner === current && pair.spawn === current.spawn &&
        pair.renderGeneration === current.renderGeneration && pair.decodeGeneration === current.decodeGeneration &&
        pair.renderIntent === current.intent && pair.canvas.width === waveform.deviceWidth &&
        pair.canvas.height === waveform.deviceHeight,
      current: pair?.owner === current && vp.remoteDisplayed && current.waveformPublished && !current.frameFailed &&
        vp.dom.remoteWrap.firstElementChild === pair.canvas && !vp.dom.remoteWrap.hidden &&
        waveform.ui.readout === document.querySelector(selector) };
  }, waveformReadoutOutput);
  const reads = async () => ({
    requests: upstream.requests.length,
    ...await page.evaluate(() => ({ decode: window.__remoteWFPosts.filter(p => p.worker === "decode" && p.kind === "decode").length,
      parses: window.__remoteWFReady.length === 1 ? window.__remoteWFReady[0].metadata.parseCount : -1 })),
  });
  const control = page.locator(receipt.control);
  const output = page.locator(waveformReadoutOutput);
  const before = await owner();
  const begin = await reads();
  const baseline = await page.evaluate(() => window.__remoteWFPosts.filter(p => p.kind === "ecg-view").at(-1).id);
  const box = await remoteBox(page);
  await page.mouse.move(box.x + box.width * 125 / 501, box.y + box.height / 2);
  const handle = await page.waitForFunction(({ baseline, selector }) => {
    const post = window.__f262HoverWire.posts.find(p => p.id > baseline && p.readout);
    const reply = post && window.__f262HoverWire.replies.find(r => r.id === post.id);
    const element = document.querySelector(selector);
    const text = element?.textContent;
    return reply?.readout && text ? { post, reply, text } : null;
  }, { baseline, selector: waveformReadoutOutput });
  await receipt.finish({ before, after: await owner(), baseline, ...await handle.jsonValue(),
    reads: { before: begin, after: await reads() },
    control: { selector: receipt.control, visible: await control.isVisible(), enabled: await control.isEnabled() },
    output: { selector: waveformReadoutOutput, visible: await output.isVisible(), owned: before.current } });
}

async function remoteWaveformMain(){
  const binary=process.env.F265_VIEWER_BINARY;
  const dpr=Number(process.env.F265_DPR||1);assert.ok(dpr===1||dpr===2);
  if(!binary)throw new Error("F265_VIEWER_BINARY must name a matched normal viewer");
  const runId = dpr === 1 && process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  if (runId) assert.equal(binary, process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY);
  const observer = runId && await import("./remote-waveform-case-receipts.mjs");
  if (process.env.OCELLI_WAVEFORM_HOVER_RUN) assert.equal(dpr, 1, "named hover requires the registered DPR 1 arm");
  let viewer,browser,directory,upstream;
  try{
    directory=await mkdtemp(join(tmpdir(),"ocelli-f265-remote-synthetic-"));
    await writeFile(join(directory,"synthetic-ecg.dcm"),waveform());
    await writeFile(join(directory,"synthetic-image-1.dcm"),image(1));
    const port=await freePort();
    upstream=await startSyntheticDicomweb({origin:`http://127.0.0.1:${port}`,study:"2.25.265001",series:"2.25.265002",
      instances:[{uid:"2.25.265003",part10:waveform()},{uid:"2.25.265004",part10:waveform(true,"2.25.265002")},{uid:"2.25.265006",part10:waveform(false,"2.25.265002",true)}]});
    viewer=await startViewer(binary,{OCELLI_PORT:String(port),OCELLI_VIEWER_STUDIES_SERVICE_URL:upstream.url,OCELLI_VIEWER_WADO_URI_URL:upstream.url+"/wado"});
    const receipt = observer && await observer.createRemoteWaveformReceipt({ runId, binary, viewerUrl: viewer.url,
      assets: JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8")),
      waveformAssets: JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_WAVEFORM_ASSETS, "utf8")) });
    const hoverReceipt = await createHoverReceipt("remote-waveform/dpr-1", viewer.url, binary);
    const {chromium}=await loadPlaywright();browser=await chromium.launch();
    const page=await newRemoteObservationPage(browser, {viewport:{width:1100,height:800},deviceScaleFactor:dpr});page.setDefaultTimeout(30000);
    const errors=[],requests=[];page.on("pageerror",e=>errors.push(e.message));
    page.on("request",r=>requests.push(new URL(r.url()).pathname));
    const admissions = [];
    if (observer) page.on("response", response => {
      const admitted = observer.remoteAdmission(response, viewer.url);
      if (admitted) admissions.push(admitted);
    });
    await page.addInitScript(namedHover=>{
      if (namedHover) window.__f262HoverWire = { posts: [], replies: [] };
      const currentRender = worker => {
        const pair = remoteOwner && remotePairs.get(remoteOwner.spawn);
        return Boolean(pair && !pair.dead && pair.owner === remoteOwner && pair.render === worker);
      };
      window.__remoteWFPosts=[];window.__remoteWFReady=[];window.__remoteWFDrawn=[];
      window.__remoteWFStatus=[];window.__remoteWFResizes=[];window.__remoteWFWheel=[];window.addEventListener("wheel",event=>window.__remoteWFWheel.push({deltaY:event.deltaY,deltaMode:event.deltaMode,ctrlKey:event.ctrlKey}),true);
      const Original=window.Worker;
      window.Worker=class extends Original{
        constructor(...args){super(...args);this.__decode=String(args[0]).includes("decode-worker");
          this.addEventListener("message",({data})=>{
            if(data?.kind==="status")window.__remoteWFStatus.push({worker:this.__decode?"decode":"render",...data});
            if(data?.kind==="waveform")window.__remoteWFReady.push(data);
            if(data?.kind==="ecg-view"){
              window.__remoteWFDrawn.push(data);
              if (namedHover) window.__f262HoverWire.replies.push({ ...data, samePair: currentRender(this) });
            }
            if(data?.kind==="resize")window.__remoteWFResizes.push(data);
          });
        }
        postMessage(...args){const data=args[0],entry={worker:this.__decode?"decode":"render",kind:data?.kind,id:data?.id,generation:data?.generation,frame:data?.frame};
          if(data?.kind==="ecg-view"){
            Object.assign(entry,{id:data.id,view:structuredClone(data.view),readout:structuredClone(data.readout),caliper:structuredClone(data.caliper)});
            if (namedHover) window.__f262HoverWire.posts.push({ ...entry, intent: data.intent, samePair: currentRender(this) });
          }
          if(data?.kind==="resize")Object.assign(entry,{intent:data.intent,width:data.width,height:data.height,dpr:data.dpr,view:structuredClone(data.view)});
          window.__remoteWFPosts.push(entry);return Reflect.apply(Original.prototype.postMessage,this,args);
        }
      };
    }, Boolean(hoverReceipt));
    await page.goto(viewer.url);await page.locator("#folder").setInputFiles(directory);
    await page.waitForFunction(()=>seriesList.length===2&&activeViewport()?.paintedImage);
    await page.locator("#series-list button",{hasText:"Trace synthetic"}).click();
    await page.waitForFunction(()=>activeViewport()?.signalDisplayed===true);
    // Give the held local signal a distinct view before covering it remotely.
    await page.getByRole("button",{name:"Amplitude −",exact:true}).click();
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
    assert.deepEqual(await page.evaluate(()=>({amplitudeScale:activeViewport().signal.view.amplitudeScale,raf:activeViewport().signal.raf})),
      {amplitudeScale:.5,raf:0},"distinct local view must finish drawing before capture");
    const localCount=requests.filter(p=>p==="/waveform").length;assert.equal(localCount,1);
    await page.evaluate(()=>{
      const vp=activeViewport();window.__heldWF=vp.signal;window.__heldWFView=vp.signal.view;
      window.__heldWFViewText=JSON.stringify(vp.signal.view);window.__heldWFLoad=vp.loadToken;
      window.__heldWFBitmap=[...vp.dom.canvas.getContext("2d").getImageData(0,0,vp.dom.canvas.width,vp.dom.canvas.height).data];
    });
    await page.click("#source-dicomweb");
    await page.locator("#remote-list button",{hasText:"2.25.265001"}).click();
    await page.locator("#remote-list button",{hasText:"2.25.265002"}).click();
    await page.locator("#remote-list button",{hasText:"2.25.265003"}).click();
    await page.waitForFunction(()=>document.querySelector("#remote-state").textContent==="The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.");
    const displayControl = receipt && await receipt.reach(page, "display");
    await page.click("#remote-display");
    await page.waitForFunction(()=>activeViewport()?.remoteDisplayed===true&&remoteOwner?.sourceKind===1);
    const traceOwner = observer && await observer.captureRemoteWaveformOwner(page);
    const remote=await page.evaluate(()=>{
      const owner=remoteOwner,pair=remotePairs.get(owner.spawn),canvas=pair.canvas;
      const copy=document.createElement("canvas");copy.width=canvas.width;copy.height=canvas.height;
      const ctx=copy.getContext("2d");ctx.drawImage(canvas,0,0);
      // Exact accepted local waveform discriminator: white trace AA adds
      // equal green/blue, red grid and brown baselines add no blue.
      const h=canvas.height/3;
      const lanes=[0,1,2].map(lane=>{
        let trace=false,label=false,background=true;
        const y=Math.round((lane+.6)*h);
        const strip=ctx.getImageData(Math.floor(canvas.width*.45),Math.max(0,y-2),Math.max(1,Math.floor(canvas.width*.1)),5).data;
        for(let i=0;i<strip.length;i+=4)if(strip[i+1]>0&&strip[i+1]===strip[i+2]&&strip[i]>=strip[i+1]&&strip[i+3]===255)trace=true;
        const off=ctx.getImageData(Math.floor(canvas.width*.45),Math.max(0,Math.round((lane+.4)*h)-2),Math.max(1,Math.floor(canvas.width*.1)),5).data;
        for(let i=0;i<off.length;i+=4)if(off[i+2]>0)background=false;
        const text=ctx.getImageData(5,Math.floor(lane*h),Math.min(120,canvas.width-5),18).data;
        for(let i=0;i<text.length;i+=4)if(text[i]>0&&text[i]===text[i+1]&&text[i+2]===0)label=true;
        return{trace,label,background};
      });
      return{width:canvas.width,height:canvas.height,lanes,
        attached:owner.vp.dom.remoteWrap.firstElementChild===canvas&&!owner.vp.dom.remoteWrap.hidden,
        ready:window.__remoteWFReady,drawn:window.__remoteWFDrawn,posts:window.__remoteWFPosts};
    });
    assert.equal(remote.attached,true);assert.deepEqual(remote.lanes,Array.from({length:3},()=>({trace:true,label:true,background:true})),"C10.9 .5mV plateaus at .6 of each default-fit lane, with distinct off-trace bands");
    assert.equal(remote.ready.length,1);assert.equal(remote.ready[0].metadata.parseCount,1);
    assert.deepEqual(remote.ready[0].metadata.channels,["I","II","III"].map(label=>({label,unit:"mV",status:null})));
    assert.equal(remote.ready[0].deviceWidth,remote.width);assert.equal(remote.ready[0].deviceHeight,remote.height);
    assert.equal(remote.drawn.length,1);assert.equal(remote.drawn[0].ok,true);assert.equal(remote.drawn[0].drawn,true);
    assert.deepEqual(remote.posts.filter(p=>p.worker==="render").map(p=>p.kind),["stage","show","ecg-view"]);
    assert.deepEqual(remote.posts.filter(p=>p.worker==="decode"&&p.kind==="decode").map(p=>p.frame),[0]);
    assert.equal(requests.filter(p=>p==="/waveform").length,localCount);
    const controls=page.locator("#ecg-controls");
    assert.equal(await controls.evaluate(node=>Boolean(node.closest("#remote"))),true,"remote toolbar must be physically reachable in Source panel");
    if (hoverReceipt) await observeRemoteHover(page, hoverReceipt, upstream);
    const channel=controls.locator("label").filter({hasText:/^I$/}).locator("input");
    await channel.uncheck();await waitRemoteView(page,{visible:[false,true,true]});
    assert.deepEqual((await remoteInk(page,.6,0,2)).lanes,[true,true]);
    await channel.check();await waitRemoteView(page,{visible:[true,true,true]});
    const gridBefore=await remoteInk(page);
    await controls.getByLabel("Grid",{exact:true}).uncheck();await waitRemoteView(page,{showGrid:false});
    const gridOff=await remoteInk(page);assert.ok(gridOff.gridRed<gridBefore.gridRed,JSON.stringify({case:"red grid disappears",before:gridBefore.gridRed,after:gridOff.gridRed}));
    assert.deepEqual(gridOff.lanes,[true,true,true]);
    const width=controls.getByLabel("Waveform line width");await width.fill("2.5");await width.press("Tab");
    await waitRemoteView(page,{lineWidth:2.5});const thick=await remoteInk(page);assert.ok(thick.blue>gridOff.blue,"actual wider traces add ink");
    await controls.getByRole("button",{name:"Amplitude −",exact:true}).click();await waitRemoteView(page,{amplitudeScale:.5});
    assert.deepEqual((await remoteInk(page,.8)).lanes,[true,true,true],"half amplitude moves plateau from .6h to .8h");
    await controls.getByRole("button",{name:"Amplitude reset",exact:true}).click();await waitRemoteView(page,{amplitudeScale:1,amplitudeOffset:0});
    const box=await remoteBox(page);
    assert.equal(remote.width,box.width*dpr);assert.equal(remote.height,box.height*dpr);
    await page.mouse.move(box.x+box.width/2,box.y+box.height/2);
    // Pinned Chromium151 emulation delivers protocol delta/DPR to the DOM.
    // Empirical DPR2 baseline delivered200 for400. Assert the intended DOM400.
    await page.keyboard.down("Control");await page.mouse.wheel(0,400*dpr);await page.keyboard.up("Control");
    await page.waitForFunction(()=>window.__remoteWFWheel.length>0);
    assert.deepEqual(await page.evaluate(()=>window.__remoteWFWheel.at(-1)),{deltaY:400,deltaMode:0,ctrlKey:true});
    await waitRemoteView(page,{timeSpan:2.004,timeStart:-.501,amplitudeScale:1});
    assert.deepEqual((await remoteInk(page)).lanes,[true,true,true]);
    await page.mouse.move(box.x+box.width/2,box.y+box.height/2);await page.mouse.down();
    await page.mouse.move(box.x+box.width/2+40,box.y+box.height/2+20);await page.mouse.up();
    const panStart=-.501-40*dpr*2.004/remote.width;
    await waitRemoteView(page,{timeStart:panStart,amplitudeOffset:-20*dpr});
    // A worker draw ACK precedes the HTML placeholder's rendering update.
    // Poll the unchanged native-derived pixels on the same attached source.
    await page.waitForFunction(({dpr,generation,decodeGeneration,intent})=>{
      const owner=remoteOwner,pair=owner&&remotePairs.get(owner.spawn),canvas=pair?.canvas;
      if(!canvas||owner.frameFailed||owner.renderGeneration!==generation||owner.decodeGeneration!==decodeGeneration||owner.intent!==intent
        ||owner.vp.dom.remoteWrap.hidden||owner.vp.dom.remoteWrap.firstElementChild!==canvas)return false;
      const copy=document.createElement("canvas");copy.width=canvas.width;copy.height=canvas.height;
      const ctx=copy.getContext("2d");ctx.drawImage(canvas,0,0);const h=canvas.height/3;
      return [0,1,2].every(lane=>{
        const y=Math.round((lane+.6)*h+20*dpr);
        const data=ctx.getImageData(Math.floor(canvas.width*.45),Math.max(0,y-2),Math.max(1,Math.floor(canvas.width*.1)),5).data;
        for(let i=0;i<data.length;i+=4)if(data[i+1]>0&&data[i+1]===data[i+2]&&data[i]>=data[i+1]&&data[i+3]===255)return true;
        return false;
      });
    },{dpr,generation:remote.ready[0].generation,decodeGeneration:remote.ready[0].decodeGeneration,intent:remote.ready[0].intent});
    assert.deepEqual((await remoteInk(page,.6,20*dpr)).lanes,[true,true,true],"actual pan maps20CSSpixels through native device extent once");
    assert.equal(requests.filter(p=>p==="/waveform").length,localCount);
    assert.deepEqual(await page.evaluate(()=>window.__remoteWFPosts.filter(p=>p.worker==="decode"&&p.kind==="decode").map(p=>p.frame)),[0]);
    assert.equal(await page.evaluate(()=>window.__remoteWFPosts.some(p=>p.worker==="render"&&(p.kind==="commands"||p.kind==="settle"))),false);
    // AC28 positive browser observations. A real viewport change while the
    // remote waveform shows must redraw the retained recording at the actual
    // new native extent under the same pair, source, generation and accepted
    // view. The poll binds the success ACK to the actual captured live
    // resize request id, so an older same-owner ACK can never satisfy it.
    // The trace gold is derived from C.10.9 and the fixture, not from the
    // worker: stored0/500/1000 with sensitivity .001 puts the .5mV plateau
    // at .6 of each default-fit lane, and the accepted pan left the
    // amplitude offset at -20*dpr, so the trace sits at +20*dpr device pixels
    // in every lane at any extent. The page and worker resize consumers are
    // pending implementation, so this scenario is expected to fail until they
    // land.
    const resizeBefore=await page.evaluate(()=>{
      const owner=remoteOwner,pair=remotePairs.get(owner.spawn),message=window.__remoteWFPosts.filter(p=>p.kind==="ecg-view").at(-1);
      window.__resizePair=pair;window.__resizeAckCount=window.__remoteWFResizes.length;
      return{spawn:owner.spawn,sourceKind:owner.sourceKind,renderGeneration:owner.renderGeneration,
        decodeGeneration:owner.decodeGeneration,intent:owner.intent,view:message.view,
        canvasWidth:pair.canvas.width,canvasHeight:pair.canvas.height,
        ecgDrawn:window.__remoteWFDrawn.filter(a=>a.ok===true&&a.drawn===true).length,
        ackTrue:window.__remoteWFResizes.filter(a=>a.ok===true&&a.drawn===true).length,
        requestCount:window.__remoteWFPosts.filter(p=>p.kind==="resize").length};
    });
    assert.equal(resizeBefore.sourceKind,1);
    await page.setViewportSize({width:960,height:700});
    // The worker's true ACK precedes the placeholder presentation. The poll
    // captures the resize request actually queued by this layout change and
    // requires the most recent qualified success for that exact id before any
    // extent or pixel is read, so an older ACK or a foreign source never
    // satisfies it.
    await waitQualifiedResize(page,{dpr,base:resizeBefore.requestCount,generation:resizeBefore.renderGeneration,
      decodeGeneration:resizeBefore.decodeGeneration,intent:resizeBefore.intent});
    const resized=await page.evaluate(()=>{
      const owner=remoteOwner,pair=window.__resizePair,canvas=pair.canvas,rect=canvas.getBoundingClientRect();
      const request=window.__resizeRequest;
      return{spawn:owner.spawn,sourceKind:owner.sourceKind,request,
        ack:window.__remoteWFResizes.find(a=>a.id===request.id),
        newAcks:window.__remoteWFResizes.slice(window.__resizeAckCount),
        requestCount:window.__remoteWFPosts.filter(p=>p.kind==="resize").length,
        lastView:window.__remoteWFPosts.filter(p=>p.kind==="ecg-view").at(-1).view,
        deviceWidth:canvas.width,deviceHeight:canvas.height,cssWidth:rect.width,cssHeight:rect.height,
        attached:owner.vp.dom.remoteWrap.firstElementChild===canvas&&!owner.vp.dom.remoteWrap.hidden,
        samePair:remotePairs.get(owner.spawn)===pair,
        ecgDrawn:window.__remoteWFDrawn.filter(a=>a.ok===true&&a.drawn===true).length,
        ackTrue:window.__remoteWFResizes.filter(a=>a.ok===true&&a.drawn===true).length,
        readyCount:window.__remoteWFReady.length,parseCounts:window.__remoteWFReady.map(r=>r.metadata.parseCount),
        decodeFrames:window.__remoteWFPosts.filter(p=>p.worker==="decode"&&p.kind==="decode").map(p=>p.frame),
        imageCommands:window.__remoteWFPosts.some(p=>p.worker==="render"&&(p.kind==="commands"||p.kind==="settle"))};
    });
    assert.ok(resized.newAcks.length>=1,"the changed layout queues at least one resize request");
    assert.equal(resized.newAcks.every(a=>a.ok===true),true,"a qualified changed resize is never refused in this positive browser");
    assert.equal(resized.ack.id,resized.request.id,"the changed ACK acknowledges the captured live request");
    assert.deepEqual(resized.ack,{kind:"resize",id:resized.request.id,ok:true,generation:resizeBefore.renderGeneration,intent:resizeBefore.intent,frame:0,deviceWidth:resized.ack.deviceWidth,deviceHeight:resized.ack.deviceHeight,drawn:true},"the resize success reply carries exactly the approved fields and no pixels");
    assert.deepEqual(resized.request,{worker:"render",kind:"resize",id:resized.request.id,generation:resizeBefore.renderGeneration,intent:resizeBefore.intent,frame:0,width:resized.request.width,height:resized.request.height,dpr,view:resized.request.view},"the resize request carries exactly the approved qualified fields and no samples");
    assert.equal(resized.requestCount,resizeBefore.requestCount+1,"the pair RAF slot coalesces the changed layout into one request");
    assert.ok(Number.isInteger(resized.request.width)&&resized.request.width>0,"the request width is the actual positive integer CSS cell width");
    assert.ok(Number.isInteger(resized.request.height)&&resized.request.height>0,"the request height is the actual positive integer CSS cell height");
    assert.equal(Object.keys(resized.request.view).length,7,"the resize request carries the complete plain seven-field view");
    assert.deepEqual(resized.request.view,resizeBefore.view,"the resize request carries the accepted view unchanged");
    // The one extent cross-check: the acknowledged extent is the queued CSS
    // cell size through the native DPR mapping, is what the page assigned,
    // and is what the attached canvas actually renders at. No placeholder and
    // no second inference anywhere else in this scenario.
    assert.equal(resized.deviceWidth,resized.ack.deviceWidth);assert.equal(resized.deviceHeight,resized.ack.deviceHeight);
    assert.equal(resized.request.width*dpr,resized.deviceWidth);assert.equal(resized.request.height*dpr,resized.deviceHeight);
    assert.equal(resized.cssWidth*dpr,resized.deviceWidth);assert.equal(resized.cssHeight*dpr,resized.deviceHeight);
    assert.equal(resized.request.width,resized.cssWidth);assert.equal(resized.request.height,resized.cssHeight);
    assert.ok(resized.deviceWidth!==resizeBefore.canvasWidth||resized.deviceHeight!==resizeBefore.canvasHeight,"the acknowledged extent is the changed actual extent");
    assert.equal(resized.attached,true);assert.equal(resized.samePair,true);
    assert.equal(resized.spawn,resizeBefore.spawn);assert.equal(resized.sourceKind,1);
    assert.equal(resized.ecgDrawn,resizeBefore.ecgDrawn,"a resize redraw is the resize ACK alone, never an extra ecg-view");
    assert.equal(resized.ackTrue,resizeBefore.ackTrue+1);
    assert.deepEqual(resized.lastView,resizeBefore.view,"the accepted view survives the resize unchanged");
    assert.equal(resized.readyCount,1);assert.deepEqual(resized.parseCounts,[1]);
    assert.deepEqual(resized.decodeFrames,[0]);assert.equal(resized.imageCommands,false);
    assert.deepEqual((await remoteInk(page,.6,20*dpr)).lanes,[true,true,true],"the retained .5mV plateaus and amplitude offset redraw at the new extent");
    // A real unchanged geometry notify must not redraw. The notify itself is
    // not assumed absent: whatever the same-size viewport change delivers
    // after the existing RAF and worker FIFO settle must not claim a draw.
    // Forcing an identical-geometry request without a real layout change needs
    // app-internal access this browser surface does not have, so the
    // drawn:false reply contract itself belongs to the mocked worker coverage.
    const unchangedBefore=await page.evaluate(()=>{
      window.__resizeAckCount=window.__remoteWFResizes.length;
      return{deviceWidth:window.__resizePair.canvas.width,deviceHeight:window.__resizePair.canvas.height,
        ecgDrawn:window.__remoteWFDrawn.filter(a=>a.ok===true&&a.drawn===true).length,
        ackTrue:window.__remoteWFResizes.filter(a=>a.ok===true&&a.drawn===true).length};
    });
    await page.setViewportSize({width:960,height:700});
    await page.evaluate(()=>new Promise(resolve=>{
      let frames=0;const step=()=>{if(++frames===6)resolve();else requestAnimationFrame(step);};requestAnimationFrame(step);
    }));
    // Main-thread RAF frames only give the page's own layout slot its chance
    // to enqueue any real same-size notify. They are not a render-worker
    // completion barrier: a wrongly delayed drawn:true after the sample would
    // otherwise pass. Drain the actual render worker through its real status
    // RPC using the page's existing RPC allocator, so every worker reply
    // queued before the barrier, any resize ACK included, is already observed
    // in __remoteWFStatus before the counts are read. A same-size public
    // notify need not enqueue a resize at all, so this is not proof that a
    // forced identical request was processed, and that forced-request
    // contract stays in the mocked worker coverage.
    await page.evaluate(()=>{
      const id=remoteNextRpcId();window.__unchangedStatusId=id;
      window.__resizePair.render.postMessage({kind:"status",id});
    });
    await page.waitForFunction(()=>window.__remoteWFStatus.some(r=>r.worker==="render"
      &&r.id===window.__unchangedStatusId&&r.ok===true));
    const unchanged=await page.evaluate(()=>({
      deviceWidth:window.__resizePair.canvas.width,deviceHeight:window.__resizePair.canvas.height,
      ecgDrawn:window.__remoteWFDrawn.filter(a=>a.ok===true&&a.drawn===true).length,
      ackTrue:window.__remoteWFResizes.filter(a=>a.ok===true&&a.drawn===true).length,
      extraAcks:window.__remoteWFResizes.slice(window.__resizeAckCount),
      decodeFrames:window.__remoteWFPosts.filter(p=>p.worker==="decode"&&p.kind==="decode").map(p=>p.frame),
      imageCommands:window.__remoteWFPosts.some(p=>p.worker==="render"&&(p.kind==="commands"||p.kind==="settle"))}));
    assert.equal(unchanged.ecgDrawn,unchangedBefore.ecgDrawn,"a real unchanged geometry notify must not redraw the signal");
    assert.equal(unchanged.ackTrue,unchangedBefore.ackTrue,"an unchanged extent and identical view never claims drawn true");
    assert.equal(unchanged.deviceWidth,unchangedBefore.deviceWidth);assert.equal(unchanged.deviceHeight,unchangedBefore.deviceHeight);
    for(const ack of unchanged.extraAcks){
      assert.deepEqual(ack,{kind:"resize",id:ack.id,ok:true,generation:resizeBefore.renderGeneration,intent:resizeBefore.intent,frame:0,deviceWidth:unchangedBefore.deviceWidth,deviceHeight:unchangedBefore.deviceHeight,drawn:false},"an unchanged reply is the qualified no-draw success");
    }
    assert.deepEqual(unchanged.decodeFrames,[0]);assert.equal(unchanged.imageCommands,false);
    assert.equal(requests.filter(p=>p==="/waveform").length,localCount);
    // Restore the original viewport while the remote waveform still owns
    // presentation, so the preserved Show Local full-RGBA comparison below
    // runs at the extent the held bitmap was captured at. The same live
    // request binding applies, and the acknowledged native extent must be the
    // originally observed extent for this exact geometry, not merely a
    // different one.
    const returnBefore=await page.evaluate(()=>{
      window.__resizeAckCount=window.__remoteWFResizes.length;
      return{deviceWidth:window.__resizePair.canvas.width,deviceHeight:window.__resizePair.canvas.height,
        requestCount:window.__remoteWFPosts.filter(p=>p.kind==="resize").length,
        ecgDrawn:window.__remoteWFDrawn.filter(a=>a.ok===true&&a.drawn===true).length,
        ackTrue:window.__remoteWFResizes.filter(a=>a.ok===true&&a.drawn===true).length,
        lastView:window.__remoteWFPosts.filter(p=>p.kind==="ecg-view").at(-1).view};
    });
    await page.setViewportSize({width:1100,height:800});
    await waitQualifiedResize(page,{dpr,base:returnBefore.requestCount,generation:resizeBefore.renderGeneration,
      decodeGeneration:resizeBefore.decodeGeneration,intent:resizeBefore.intent});
    const returned=await page.evaluate(()=>{
      const owner=remoteOwner,pair=window.__resizePair,canvas=pair.canvas,rect=canvas.getBoundingClientRect();
      const request=window.__resizeRequest;
      return{spawn:owner.spawn,sourceKind:owner.sourceKind,request,
        ack:window.__remoteWFResizes.find(a=>a.id===request.id),
        newAcks:window.__remoteWFResizes.slice(window.__resizeAckCount),
        requestCount:window.__remoteWFPosts.filter(p=>p.kind==="resize").length,
        lastView:window.__remoteWFPosts.filter(p=>p.kind==="ecg-view").at(-1).view,
        deviceWidth:canvas.width,deviceHeight:canvas.height,cssWidth:rect.width,cssHeight:rect.height,
        attached:owner.vp.dom.remoteWrap.firstElementChild===canvas&&!owner.vp.dom.remoteWrap.hidden,
        samePair:remotePairs.get(owner.spawn)===pair,
        ecgDrawn:window.__remoteWFDrawn.filter(a=>a.ok===true&&a.drawn===true).length,
        ackTrue:window.__remoteWFResizes.filter(a=>a.ok===true&&a.drawn===true).length,
        readyCount:window.__remoteWFReady.length,parseCounts:window.__remoteWFReady.map(r=>r.metadata.parseCount),
        decodeFrames:window.__remoteWFPosts.filter(p=>p.worker==="decode"&&p.kind==="decode").map(p=>p.frame),
        imageCommands:window.__remoteWFPosts.some(p=>p.worker==="render"&&(p.kind==="commands"||p.kind==="settle"))};
    });
    assert.ok(returned.newAcks.length>=1,"the restored layout queues at least one resize request");
    assert.equal(returned.newAcks.every(a=>a.ok===true),true,"a qualified restored resize is never refused in this positive browser");
    assert.equal(returned.ack.id,returned.request.id,"the restored ACK acknowledges the captured live request");
    assert.deepEqual(returned.ack,{kind:"resize",id:returned.request.id,ok:true,generation:resizeBefore.renderGeneration,intent:resizeBefore.intent,frame:0,deviceWidth:returned.ack.deviceWidth,deviceHeight:returned.ack.deviceHeight,drawn:true},"the restored resize success reply carries exactly the approved fields and no pixels");
    assert.deepEqual(returned.request,{worker:"render",kind:"resize",id:returned.request.id,generation:resizeBefore.renderGeneration,intent:resizeBefore.intent,frame:0,width:returned.request.width,height:returned.request.height,dpr,view:returned.request.view},"the restored resize request carries exactly the approved qualified fields and no samples");
    assert.equal(returned.requestCount,returnBefore.requestCount+1,"the pair RAF slot coalesces the restored layout into one request");
    assert.ok(Number.isInteger(returned.request.width)&&returned.request.width>0,"the restored request width is the actual positive integer CSS cell width");
    assert.ok(Number.isInteger(returned.request.height)&&returned.request.height>0,"the restored request height is the actual positive integer CSS cell height");
    assert.equal(Object.keys(returned.request.view).length,7,"the restored resize request carries the complete plain seven-field view");
    assert.deepEqual(returned.request.view,resizeBefore.view,"the restored resize request carries the accepted view unchanged");
    assert.equal(returned.deviceWidth,returned.ack.deviceWidth);assert.equal(returned.deviceHeight,returned.ack.deviceHeight);
    assert.equal(returned.request.width*dpr,returned.deviceWidth);assert.equal(returned.request.height*dpr,returned.deviceHeight);
    assert.equal(returned.cssWidth*dpr,returned.deviceWidth);assert.equal(returned.cssHeight*dpr,returned.deviceHeight);
    assert.equal(returned.request.width,returned.cssWidth);assert.equal(returned.request.height,returned.cssHeight);
    assert.equal(returned.ack.deviceWidth,remote.width);
    assert.equal(returned.ack.deviceHeight,remote.height,"the restored native extent is the originally observed extent for the original geometry");
    assert.equal(returned.attached,true);assert.equal(returned.samePair,true);
    assert.equal(returned.spawn,resizeBefore.spawn);assert.equal(returned.sourceKind,1);
    assert.equal(returned.ecgDrawn,returnBefore.ecgDrawn,"the restored redraw is the resize ACK alone, never an extra ecg-view");
    assert.equal(returned.ackTrue,returnBefore.ackTrue+1);
    assert.deepEqual(returned.lastView,resizeBefore.view,"the accepted view survives the restored resize unchanged");
    assert.equal(returned.readyCount,1);assert.deepEqual(returned.parseCounts,[1]);
    assert.deepEqual(returned.decodeFrames,[0]);assert.equal(returned.imageCommands,false);
    assert.deepEqual((await remoteInk(page,.6,20*dpr)).lanes,[true,true,true],"the retained plateaus and amplitude offset redraw at the restored extent");
    await page.click("#remote-local");
    await page.waitForFunction(()=>activeViewport()?.signalDisplayed===true&&!activeViewport().remoteDisplayed);
    // Show local may complete its held-record redraw at the existing RAF.
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
    const restored=await page.evaluate(()=>{
      const vp=activeViewport(),bytes=vp.dom.canvas.getContext("2d").getImageData(0,0,vp.dom.canvas.width,vp.dom.canvas.height).data;
      return{record:vp.signal===window.__heldWF,view:vp.signal.view===window.__heldWFView,
        viewText:JSON.stringify(vp.signal.view)===window.__heldWFViewText,load:vp.loadToken===window.__heldWFLoad,
        pixels:bytes.length===window.__heldWFBitmap.length&&bytes.every((v,i)=>v===window.__heldWFBitmap[i]),
        remoteGone:vp.dom.remoteWrap.hidden&&vp.dom.remoteWrap.childElementCount===0};
    });
    assert.deepEqual(restored,{record:true,view:true,viewText:true,load:true,pixels:true,remoteGone:true});
    assert.equal(await controls.evaluate(node=>node.closest("#remote")===null),true,"local toolbar returns to its original inspector home");
    await page.locator("#remote-list button",{hasText:"2.25.265004"}).click();
    await page.waitForFunction(()=>document.querySelector("#remote-state").textContent==="The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.");
    await page.click("#remote-display");await page.waitForFunction(()=>activeViewport()?.remoteDisplayed===true&&remoteOwner?.sourceKind===1);
    const caliperOwnerBefore = observer && await observer.captureRemoteWaveformOwner(page);
    const caliperControl = receipt && await receipt.reach(page, "caliper");
    const beforeToggle=await page.evaluate(()=>window.__remoteWFDrawn.length);
    const caliperToggle=controls.getByRole("button",{name:"Caliper",exact:true});
    await caliperToggle.click();assert.equal(await caliperToggle.getAttribute("aria-pressed"),"true");
    await page.waitForFunction(count=>{
      const message=window.__remoteWFPosts.filter(p=>p.kind==="ecg-view").at(-1);
      const ack=message&&window.__remoteWFDrawn.find(a=>a.id===message.id);
      return window.__remoteWFDrawn.length>count&&ack?.ok===true&&ack.drawn===true&&message.view.timeSpan===1.002;
    },beforeToggle);
    const caliperBox=await remoteBox(page);
    // fs500, duration501/500: x0 and x500/501 address original indices0/500.
    // Native calibration yields .5mV and-1.5mV. End y lies in laneIII,
    // but the caliper must report starting laneI,1s and2mV.
    await page.mouse.move(caliperBox.x,caliperBox.y+caliperBox.height/6);await page.mouse.down();
    await page.mouse.move(caliperBox.x+caliperBox.width*500/501,caliperBox.y+caliperBox.height*5/6);await page.mouse.up();
    await page.waitForFunction(()=>{
      const message=window.__remoteWFPosts.filter(p=>p.kind==="ecg-view").at(-1);
      const ack=message&&window.__remoteWFDrawn.find(a=>a.id===message.id);
      const owner=remoteOwner,output=document.getElementById("ecg-caliper-readout"),toolbar=document.getElementById("ecg-controls");
      if(!owner?.vp.remoteDisplayed||owner.frameFailed||owner.vp.dom.remoteWrap.hidden||toolbar?.hidden||owner.waveform?.ui?.caliper!==output)return false;
      const rect=output?.getBoundingClientRect();
      return ack?.ok===true&&ack.drawn===true&&ack.generation===owner.renderGeneration&&ack.intent===owner.intent&&ack.frame===0
        &&ack.caliper?.deltaSeconds===1&&ack.caliper?.deltaValue===2&&ack.caliper?.channel===0&&ack.caliper?.unit==="mV"
        &&rect.width>0&&rect.height>0&&output.textContent.includes("1 s, 2 mV");
    });
    const caliperOutput=controls.locator("#ecg-caliper-readout");
    await caliperOutput.scrollIntoViewIfNeeded();assert.equal(await caliperOutput.isVisible(),true);
    assert.match(await controls.innerText(),/1 s, 2 mV/);
    const caliperAck=await page.evaluate(()=>{
      const message=window.__remoteWFPosts.filter(p=>p.kind==="ecg-view").at(-1);
      return window.__remoteWFDrawn.find(a=>a.id===message.id);
    });
    assert.equal(requests.filter(p=>p==="/waveform").length,localCount);
    assert.equal(await page.evaluate(()=>window.__remoteWFReady.length),2);
    assert.deepEqual(await page.evaluate(()=>window.__remoteWFReady.map(r=>r.metadata.parseCount)),[1,1]);
    assert.deepEqual(await page.evaluate(()=>window.__remoteWFPosts.filter(p=>p.worker==="decode"&&p.kind==="decode").map(p=>p.frame)),[0,0]);
    assert.equal(await page.evaluate(()=>window.__remoteWFPosts.some(p=>p.worker==="render"&&(p.kind==="commands"||p.kind==="settle"))),false);
    const namedWitness = observer && {
      trace: { control: displayControl, owner: traceOwner, ready: remote.ready[0], ack: remote.drawn[0],
        lanes: remote.lanes, restored,
        resize: { changed: resized.ack, returned: returned.ack, unchangedAcks: unchanged.extraAcks.length } },
      caliper: { control: caliperControl, ownerBefore: caliperOwnerBefore, owner: await observer.captureRemoteWaveformOwner(page),
        ready: await page.evaluate(() => window.__remoteWFReady.at(-1)), ack: caliperAck,
        output: { visible: await caliperOutput.isVisible(), text: await caliperOutput.textContent(),
          pressed: await caliperToggle.getAttribute("aria-pressed") } },
      admissions: [...admissions], upstream: [...upstream.requests],
    };
    // AC9: finite f64 inputs, but32767*1e38=3.2767e42 exceeds finite f32.
    // Stage must refuse by its native code, retire its body, retain the
    // committed local pixels and allow a valid refetch on the same pair.
    // Display is deliberately unavailable until the prior owner is released.
    await page.evaluate(()=>{window.__calibrationPair=remotePairs.get(remoteOwner.spawn);});
    await page.click("#remote-local");
    await page.waitForFunction(()=>activeViewport()?.signalDisplayed===true&&!activeViewport().remoteDisplayed);
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
    await page.evaluate(()=>{
      const pair=window.__calibrationPair,canvas=activeViewport().dom.canvas;
      const copy=document.createElement("canvas");copy.width=canvas.width;copy.height=canvas.height;
      const ctx=copy.getContext("2d");ctx.drawImage(canvas,0,0);
      window.__beforeCalibrationRefusal={pair,canvas,width:canvas.width,height:canvas.height,bytes:[...ctx.getImageData(0,0,copy.width,copy.height).data],ready:window.__remoteWFReady.length,drawn:window.__remoteWFDrawn.length};
    });
    await page.locator("#remote-list button",{hasText:"2.25.265006"}).click();
    await page.waitForFunction(()=>document.querySelector("#remote-state").textContent==="The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.");
    await page.click("#remote-display");
    await page.waitForFunction(()=>window.__remoteWFStatus.some(r=>r.worker==="decode"&&r.ok===false&&r.code==="waveform-calibration"));
    await page.waitForFunction(()=>!remoteDisplayBusy);
    // Error replies carry the code, not status fields. Ask the same real
    // decoder for its qualified physical status after its cleanup FIFO.
    await page.evaluate(()=>{
      const id=remoteNextRpcId();window.__calibrationStatusId=id;
      window.__beforeCalibrationRefusal.pair.decode.postMessage({kind:"status",id});
    });
    await page.waitForFunction(()=>window.__remoteWFStatus.some(r=>r.worker==="decode"&&r.id===window.__calibrationStatusId&&r.ok===true));
    const refusal=await page.evaluate(()=>{
      const held=window.__beforeCalibrationRefusal,canvas=held.canvas,copy=document.createElement("canvas");
      copy.width=canvas.width;copy.height=canvas.height;const ctx=copy.getContext("2d");ctx.drawImage(canvas,0,0);
      const bytes=ctx.getImageData(0,0,copy.width,copy.height).data;
      const status=window.__remoteWFStatus.findLast(r=>r.worker==="decode"&&r.code==="waveform-calibration");
      const physical=window.__remoteWFStatus.find(r=>r.worker==="decode"&&r.id===window.__calibrationStatusId&&r.ok===true);
      return{code:status.code,staged:physical.staged,poisoned:physical.poisoned,
        samePair:remotePairs.get(held.pair.spawn)===held.pair,
        readyUnchanged:window.__remoteWFReady.length===held.ready,drawnUnchanged:window.__remoteWFDrawn.length===held.drawn,
        pixels:bytes.length===held.bytes.length&&bytes.every((v,i)=>v===held.bytes[i]),
        localVisible:activeViewport().dom.canvas===canvas&&activeViewport().signalDisplayed&&!activeViewport().remoteDisplayed&&activeViewport().dom.remoteWrap.hidden,
        localRecord:activeViewport().signal===window.__heldWF,localView:activeViewport().signal.view===window.__heldWFView,
        localViewText:JSON.stringify(activeViewport().signal.view)===window.__heldWFViewText,
        extent:canvas.width===held.width&&canvas.height===held.height,
        actuallyVisible:canvas.checkVisibility({checkOpacity:true,checkVisibilityCSS:true})&&canvas.getBoundingClientRect().width>0&&canvas.getBoundingClientRect().height>0,
        message:document.querySelector("#remote-state").textContent};
    });
    assert.deepEqual({...refusal,message:undefined},{code:"waveform-calibration",staged:false,poisoned:false,samePair:true,readyUnchanged:true,drawnUnchanged:true,pixels:true,localVisible:true,localRecord:true,localView:true,localViewText:true,extent:true,actuallyVisible:true,message:undefined});
    assert.match(refusal.message,/waveform-calibration/,"actual UI names the native calibration refusal");
    await page.locator("#remote-list button",{hasText:"2.25.265003"}).click();
    await page.waitForFunction(()=>document.querySelector("#remote-state").textContent==="The remote instance is fetched and validated. Choose Display to show it. The local image is unchanged.");
    await page.click("#remote-display");
    await page.waitForFunction(()=>window.__remoteWFReady.length===3&&remoteOwner?.waveformPublished===true);
    // Native draw completion precedes the HTML placeholder's presentation.
    // Keep the independently derived .6-lane gold and qualify this retry.
    await page.waitForFunction(()=>{
      const owner=remoteOwner,pair=owner&&remotePairs.get(owner.spawn),canvas=pair?.canvas,ready=window.__remoteWFReady.at(-1);
      if(!canvas||pair!==window.__beforeCalibrationRefusal.pair||owner.frameFailed||!owner.waveformPublished
        ||owner.renderGeneration!==ready?.generation||owner.decodeGeneration!==ready.decodeGeneration||owner.intent!==ready.intent
        ||owner.vp.dom.remoteWrap.hidden||owner.vp.dom.remoteWrap.firstElementChild!==canvas
        ||canvas.width!==ready.deviceWidth||canvas.height!==ready.deviceHeight)return false;
      const copy=document.createElement("canvas");copy.width=canvas.width;copy.height=canvas.height;
      const ctx=copy.getContext("2d");ctx.drawImage(canvas,0,0);const h=canvas.height/3;
      return [0,1,2].every(lane=>{
        const data=ctx.getImageData(Math.floor(canvas.width*.45),Math.max(0,Math.round((lane+.6)*h)-2),Math.max(1,Math.floor(canvas.width*.1)),5).data;
        for(let i=0;i<data.length;i+=4)if(data[i+1]>0&&data[i+1]===data[i+2]&&data[i]>=data[i+1]&&data[i+3]===255)return true;
        return false;
      });
    });
    assert.deepEqual((await remoteInk(page)).lanes,[true,true,true]);
    assert.equal(await page.evaluate(()=>remotePairs.get(remoteOwner.spawn)===window.__beforeCalibrationRefusal.pair),true);
    assert.deepEqual(await page.evaluate(()=>window.__remoteWFReady.map(r=>r.metadata.parseCount)),[1,1,1]);
    await page.click("#remote-local");await page.waitForFunction(()=>activeViewport()?.signalDisplayed===true&&!activeViewport().remoteDisplayed);
    assert.equal(requests.filter(p=>p==="/waveform").length,localCount);assert.deepEqual(errors,[]);
    if (receipt) await receipt.finish(namedWitness);
    console.log(JSON.stringify({scope:"actual remote waveform controls, live-request bound changed and restored resize extents with a render-worker status drain before the unchanged-geometry no-redraw counts, native calibrated1s2mV start-lane caliper and held-local restoration",dpr,remote,restored,caliperAck,
      resize:{ack:resized.ack,returnAck:returned.ack,request:{width:resized.request.width,height:resized.request.height,dpr:resized.request.dpr},unchangedAcks:unchanged.extraAcks.length,unchangedRenderStatusId:await page.evaluate(()=>window.__unchangedStatusId)}}));
  }finally{
    try{if(browser)await browser.close();}finally{
      try{if(viewer)await stopViewer(viewer.child);}finally{
        try{if(upstream)await upstream.close();}finally{if(directory)await rm(directory,{recursive:true,force:true});}
      }
    }
  }
}
remoteWaveformMain().catch(e=>{console.error(e);process.exitCode=1;});
