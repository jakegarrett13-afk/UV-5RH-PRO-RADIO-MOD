"""Read PRO0.9 status without keying RF; capture before any other CPS session."""
import argparse
import json
from pathlib import Path
import struct
import re
import time
import serial
from pro_readback import Reader
from clock_check import parse_clock
from verify_pro_ptt_calibration import connect_diagnostic,parse_ptt

def parse_info(data):
    if (len(data)!=44 or data[:4]!=b'TXG1' or data[31]!=4 or data[14]!=0
            or any(data[8:12]) or any(data[32:36]) or data[36]>2 or data[38]!=2
            or data[39]>1 or data[40]>1):
        raise ValueError('Not the general-TX build with development limits removed')
    return {'frequency_hz':struct.unpack_from('<I',data,4)[0],'development_cutoff_ms':0,
        'general_tx_available':True,'normal_ptt_available':bool(data[12]),'active':bool(data[13]),
        'stop_reason':data[15],'transmissions':struct.unpack_from('<H',data,16)[0],
        'last_pa_word':struct.unpack_from('<H',data,18)[0],'last_rf_ms':struct.unpack_from('<I',data,20)[0],
        'raw_ptt':bool(data[28]),'qualified_ptt':bool(data[29]),'stop_errors':data[30],
        'selected_power':('low','medium','high')[data[36]],'last_power_raw':data[37]}

def device_id(settings):
    raw=settings[40:56]
    if len(raw)!=16 or raw[:3]!=b'ID\x01' or raw[3]>12:return ''
    return raw[4:4+raw[3]].decode('ascii')

def parse_timing(data):
    if len(data)!=32 or data[:4]!=b'TMG1' or data[4]!=1:raise ValueError('Invalid timing/stack report')
    requested,legacy,actual,used,free,sp=struct.unpack_from('<6I',data,8)
    if requested!=100 or not 100<=actual<=105 or data[5]!=1 or free<256:
        raise ValueError('Timing or overlay stack guard failed')
    return {'requested_ms':requested,'legacy_loop_ms':legacy,'timer_delay_ms':actual,
        'stack_used_bytes':used,'stack_free_bytes':free,'current_sp':hex(sp),'stack_guard_intact':True}

def parse_aprs(data):
    if len(data)!=64 or data[:4]!=b'APR1' or data[4:8] not in (b'APR1',b'APR2'):raise ValueError('Invalid APRS report')
    c=data[4:36]
    if c[4]>1 or c[5]>=5 or c[19]>=4 or c[20]>=3 or c[21]>=3 or c[22]>=4 or (c[:4]==b'APR1' and any(c[23:])):
        raise ValueError('Invalid APRS settings')
    callsign='' if c[:4]==b'APR1' else c[23:32].decode('ascii').rstrip(' ')
    if callsign and (not re.fullmatch(r'[A-Za-z0-9]{1,6}(?:-(?:[0-9]|1[0-5]))?',callsign)
                     or not any(v.isalpha() for v in callsign.split('-')[0])):
        raise ValueError('Invalid APRS callsign')
    frequency=struct.unpack_from('<I',c,6)[0]
    count,last,report_hz,bits,late,cpu=struct.unpack_from('<6I',data,36)
    if cpu not in (8_000_000,64_000_000) or data[60]>1 or data[61]>1 or any(data[62:]):
        raise ValueError('Invalid APRS runtime values')
    return {'beacons_enabled':bool(c[4]),'interval_seconds':(30,60,120,300,600)[c[5]],
        'report_frequency_hz':frequency,'report_channel':'current' if not frequency else 'custom',
        'device_id':c[10:19].decode('ascii').rstrip(' '),
        'callsign':callsign,'source_id':callsign or c[10:19].decode('ascii').rstrip(' '),
        'path':('DIRECT','WIDE1-1','WIDE2-1','WIDE1-1,WIDE2-1')[c[19]],
        'power':('low','medium','high')[c[20]],'symbol':('person','car','home')[c[21]],
        'tx_delay_ms':(100,200,300,500)[c[22]],'packets_sent':count,
        'last_sent_uptime_ms':None if last==0xffffffff else last,'last_frequency_hz':report_hz,
        'last_symbol_count':bits,'max_symbol_late_us':round(late*1_000_000/cpu,3),
        'manual_beacon_pending':bool(data[60]),'gps_fix':bool(data[61])}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--port',default='COM5')
    p.add_argument('--kernel',choices=('radio-0.9','radio-0.9.1','radio-0.10','radio-0.10.1','radio-0.11','radio-0.12','radio-0.12.1','radio-0.12.2','radio-0.13','radio-0.13.1','radio-0.14','radio-0.14.1','radio-0.14.2','radio-0.14.3','radio-0.14.4','radio-0.14.5','radio-0.14.6'),default='radio-0.14.6')
    p.add_argument('--timing',action='store_true')
    p.add_argument('--boot',action='store_true',help='Read0.11 startup fade timing')
    p.add_argument('--screen',action='store_true',help='Read0.12 last runtime backlight state')
    p.add_argument('--aprs',action='store_true',help='Read0.13 APRS configuration/counters without transmitting')
    p.add_argument('--expect-inhibit',choices=('on','off'),default='off');args=p.parse_args()
    out=Path(__file__).resolve().parent.parent/'artifacts'/args.kernel
    report={'success':False,'read_only':True,'pc_keys_transmitter':False}
    try:
        with serial.Serial(args.port,115200,timeout=3,write_timeout=5) as port:
            r=Reader(port);connect_diagnostic(r)
            try:
                report['info']=info=parse_info(r.request(0x54));report['clock']=parse_clock(r.request(0x48))
                report['hardware']=r.status();report['ptt']=parse_ptt(r.request(0x4b,1))
                mic=r.request(0x54,1);tail=r.request(0x54,2);settings=r.request(0x52,0x9000)
                if len(mic)!=8 or mic[:4]!=b'MIC2' or len(settings)!=168 or len(tail)!=32 or tail[:4]!=b'TAL1':raise RuntimeError('Diagnostic format differs')
                report.update(device_id=device_id(settings),tx_inhibit=bool(mic[7]),band_lock=settings[29],mic_step=mic[4],wide_fm=bool(mic[5]),
                    tail_enabled=bool(tail[5]),tails_sent=struct.unpack_from('<I',tail,8)[0],last_tail_ms=struct.unpack_from('<I',tail,12)[0],
                    tail_setup_errors=struct.unpack_from('<H',tail,24)[0],tail_cutoff_errors=struct.unpack_from('<H',tail,26)[0])
                debug=r.request(0x55);report['rf_debug_hex']=debug.hex()
                if args.timing:
                    started=time.monotonic();raw=r.request(0x4b,4)
                    report['timing_round_trip_ms']=round((time.monotonic()-started)*1000,2)
                    report['timing_raw_hex']=raw.hex();report['timing']=parse_timing(raw)
                if args.boot:
                    raw=r.request(0x4b,5)
                    if len(raw)!=16 or raw[:4]!=b'BTF1':raise ValueError('Invalid boot timing report')
                    target,image_ready,main_ready=struct.unpack_from('<3I',raw,4)
                    report['boot']={'target_ms':target,'image_ready_ms':image_ready,'main_screen_ready_ms':main_ready,'enabled':settings[30]!=0}
                    expected=3500 if args.kernel in ('radio-0.14.1','radio-0.14.2','radio-0.14.3','radio-0.14.4','radio-0.14.5','radio-0.14.6') else 3000
                    if target!=expected or not main_ready or (settings[30]!=0 and not expected<=main_ready<=expected+500):
                        raise ValueError('Startup is outside the configured timing budget')
                if args.screen:
                    raw=r.request(0x4b,6)
                    if not (len(raw)==20 and raw[:4]==b'BKL1' or len(raw)==32 and raw[:4]==b'BKL2'):raise ValueError('Invalid screen status')
                    remaining,flags,at,dac=struct.unpack_from('<4I',raw,4)
                    report['screen']={'remaining_ms':remaining,'requested_on':bool(flags&1),
                        'rx_audio_open':bool(flags&2),'transmitting':bool(flags&4),
                        'app_hold':bool(flags&8),'timeout_setting':(flags>>8)&255,
                        'last_runtime_update_ms':at,'dac_word':dac,
                        'keypad_lamps_off':bool(flags&0x10000) if args.kernel in ('radio-0.12.1','radio-0.12.2','radio-0.13','radio-0.13.1','radio-0.14','radio-0.14.1','radio-0.14.2','radio-0.14.3','radio-0.14.4','radio-0.14.5','radio-0.14.6') else None,
                        'lcd_brightness_zero':dac==0 if args.kernel in ('radio-0.12.2','radio-0.13','radio-0.13.1','radio-0.14','radio-0.14.1','radio-0.14.2','radio-0.14.3','radio-0.14.4','radio-0.14.5','radio-0.14.6') else None}
                    if len(raw)==32:
                        output,control,gpio=struct.unpack_from('<3I',raw,20)
                        report['screen'].update(lcd_dac_output=output,dac_control=hex(control),pa5_mode=(gpio>>20)&15)
                if args.aprs:
                    report['aprs']=parse_aprs(r.request(0x4b,7))
                if info['active'] or info['raw_ptt'] or info['qualified_ptt']:raise RuntimeError('Release PTT before checking')
                if report['clock']['status']!=0 or report['tx_inhibit']!=(args.expect_inhibit=='on'):raise RuntimeError('Clock or requested TXINH state differs')
                report['success']=True
            finally:r.request(0x45)
    finally:(out/'general_tx_status_report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report,indent=2))

if __name__=='__main__':main()
