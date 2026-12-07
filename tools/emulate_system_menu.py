"""Execute the actual System ARM overlay and validate rows, without peripherals."""
import argparse
import json
from pathlib import Path
import re
import struct
import sys
ROOT=Path(__file__).resolve().parent.parent
sys.path.insert(0,str(ROOT/'.tools/python'))
from unicorn import Uc,UC_ARCH_ARM,UC_MODE_THUMB,UC_MODE_MCLASS,UC_HOOK_CODE
from unicorn.arm_const import UC_CPU_ARM_CORTEX_M3,UC_ARM_REG_R0,UC_ARM_REG_R1,UC_ARM_REG_R2,UC_ARM_REG_R3,UC_ARM_REG_SP,UC_ARM_REG_LR,UC_ARM_REG_PC

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--kernel',default='radio-0.9.1');args=p.parse_args()
    api_source=(ROOT/'firmware-pro/radio/abi/src/lib.rs').read_text().split('pub struct Api {',1)[1].split('\n}',1)[0]
    names=re.findall(r'^    pub (\w+):',api_source,re.M)
    package=(ROOT/'artifacts'/f'{args.kernel}-apps/settings.app').read_bytes()
    offset,length,bss,entry,crc=struct.unpack_from('<5I',package,68)
    cpu=Uc(UC_ARCH_ARM,UC_MODE_THUMB|UC_MODE_MCLASS);cpu.ctl_set_cpu_model(UC_CPU_ARM_CORTEX_M3)
    cpu.mem_map(0x08000000,0x10000);cpu.mem_map(0x20000000,0x10000)
    cpu.mem_write(0x20000800,package[offset:offset+length]);api=0x20000000;stop=0x08000000
    for i in range(len(names)):cpu.mem_write(api+4*i,struct.pack('<I',0x08000101+i*4))
    settings=(ROOT/'artifacts/radio-0.9/settings_after_device_id.bin').read_bytes()
    draws=[];once=[True];low=[0x20004000];registers=(UC_ARM_REG_R0,UC_ARM_REG_R1,UC_ARM_REG_R2,UC_ARM_REG_R3)
    expected=['DEVICE ID','FLOCK','LAT','LON','BAT ADC','BOOTSCR','BOOTSND','VER','CHIPID','RESET']
    def hook(u,address,size,context):
        low[0]=min(low[0],u.reg_read(UC_ARM_REG_SP))
        if address==stop:u.emu_stop();return
        if not 0x08000100<=address<0x08000100+4*len(names):return
        name=names[(address-0x08000100)//4];r0,r1,r2,r3=[u.reg_read(r) for r in registers];result=0
        if name=='handoff_read' and once[0]:u.mem_write(r0,b'\xa5\x06\x01');once[0]=False;result=3
        elif name=='settings_read':u.mem_write(r0,settings);result=1
        elif name=='side_cfg_read':u.mem_write(r0,bytes(r1));result=1
        elif name=='settings_get':result={0:3,7:0x4829}.get(r0,0)
        elif name=='battery_raw12_avg':result=2090
        elif name=='draw_list':
            start,selected,total,arrows=struct.unpack('<4I',bytes(u.mem_read(u.reg_read(UC_ARM_REG_SP),16)))
            rows=[]
            for i in range(r3):
                raw=bytes(u.mem_read(r2+i*38,38));label=raw[:16].split(b'\0')[0].decode('ascii');value=raw[16:34].split(b'\0')[0].decode('ascii')
                assert label==(expected[start+i] if start+i<total else '')
                rows.append({'label':label,'value':value,'has_value':raw[34]})
            draws.append({'start':start,'selected':selected,'total':total,'rows':rows})
        elif name=='app_fault':raise RuntimeError('ARM overlay fault')
        u.reg_write(UC_ARM_REG_R0,result);u.reg_write(UC_ARM_REG_PC,u.reg_read(UC_ARM_REG_LR))
    cpu.hook_add(UC_HOOK_CODE,hook)
    def run(event,arg=0):
        for reg,value in zip(registers,(0x20000300,api,event,arg)):cpu.reg_write(reg,value)
        cpu.reg_write(UC_ARM_REG_SP,0x20003c00);cpu.reg_write(UC_ARM_REG_LR,stop|1)
        cpu.emu_start(0x20000800+entry,stop,count=2000000)
        if cpu.reg_read(UC_ARM_REG_PC)!=stop:raise RuntimeError('ARM instruction limit')
    run(0);run(3)
    for _ in range(10):run(1,15|(2<<8));run(3)
    report={'success':True,'kernel':args.kernel,'draws_checked':len(draws),'minimum_app_only_sp':hex(low[0]),
        'scope':'Actual ARM app with mocked kernel callbacks, not a physical stack/render measurement','draws':draws}
    (ROOT/'artifacts'/args.kernel/'system_arm_rows.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps({k:v for k,v in report.items() if k!='draws'},indent=2))

if __name__=='__main__':main()
