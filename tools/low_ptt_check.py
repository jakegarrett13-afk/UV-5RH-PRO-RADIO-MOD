"""Read physical-PTT TX configuration/results; never keys or arms RF."""
import argparse
import json
from pathlib import Path
import struct
import serial
import pro_readback as pro
from clock_check import parse_clock
from verify_pro_ptt_calibration import connect_diagnostic, parse_ptt, parse_profile

POWER_NAMES=("low","medium","high")
PA_WORDS=(0x77a0,0xaba0,0xf8bf)

def parse_info(data):
    if (len(data) not in (36,44) or data[:4]!=b"TXN1"
            or data[31]!=(3 if len(data)==44 else 2) or data[14]!=1
            or struct.unpack_from("<I",data,4)[0]!=462650000
            or struct.unpack_from("<I",data,8)[0]!=3000
            or struct.unpack_from("<I",data,32)[0]!=0):
        raise ValueError("Not the reviewed normal-PTT capability")
    result={"version":data[31],"normal_ptt_available":bool(data[12]),"active":bool(data[13]),"stop_reason":data[15],
            "transmissions":struct.unpack_from("<H",data,16)[0],"last_pa_word":struct.unpack_from("<H",data,18)[0],
            "last_duration_ms":struct.unpack_from("<I",data,20)[0],"selected_tx_frequency_hz":struct.unpack_from("<I",data,24)[0],
            "raw_ptt":bool(data[28]),"qualified_ptt":bool(data[29]),"stop_write_errors":data[30]}
    if len(data)==44:
        count=result["transmissions"]
        if (data[36]>2 or data[37] not in ((0,1,2) if count else (255,)) or data[38]!=2
                or data[39]>1 or data[40]>1 or data[41]!=0):
            raise ValueError("Invalid selected-power diagnostic")
        result.update(selected_power=POWER_NAMES[data[36]],last_power=POWER_NAMES[data[37]] if count else None,
                      master_side=data[39],channel_mode=bool(data[40]),channel_number=struct.unpack_from("<H",data,42)[0])
    return result

def parse_mic(data):
    if len(data)!=8 or data[:4]!=b"MIC2" or data[4]>31 or data[5]>1 or data[7]>1:
        raise ValueError("Invalid normal mic-control diagnostic")
    setting=data[6]
    expected=setting-1 if 1<=setting<=32 else 31
    if data[4]!=expected: raise ValueError("MIC menu setting and hardware trim disagree")
    return {"mic_step":data[4],"wide_fm":bool(data[5]),"stored_mic_setting":setting,"tx_inhibit":bool(data[7])}

def parse_tail(data):
    if (len(data)!=32 or data[:4]!=b"TAL1" or data[4] not in (1,2)
            or data[5]>1 or data[7]>(1 if data[4]==1 else 15)):
        raise ValueError("Invalid tail diagnostic")
    gain=None if data[6]==255 else data[6]
    if gain is not None and not 1<=gain<=127: raise ValueError("Invalid factory tail gain")
    count,duration=struct.unpack_from("<II",data,8)
    tone,control,mute,saved,errors,cutoff=struct.unpack_from("<6H",data,16)
    limit=struct.unpack_from("<I",data,28)[0]
    if limit!=3000: raise ValueError("Tail changed the reviewed total RF limit")
    version=data[4]
    if count:
        if gain is None or control!=(0x9000|gain):
            raise ValueError("Tail control/gain readback differs")
        if version==1:
            if tone!=0x0471 or mute!=(saved|0x8000):
                raise ValueError("Tail tone/mute readback differs")
        else:
            expected_flags=(2 if tone==0x0471 else 4 if tone==0 else 0)|8
            if tone not in (0,0x0471) or data[7]&14!=expected_flags:
                raise ValueError("Tail readback flags differ from raw observations")
    return {"version":version,"enabled":bool(data[5]),"factory_gain":gain,"active":bool(data[7]&1),
            "tone_readback_verified":bool(data[7]&2) if version==2 else bool(count),
            "tone_zero_readback":bool(data[7]&4) if version==2 else False,
            "control_readback_verified":bool(data[7]&8) if version==2 else bool(count),
            "voice_mute_write_used":version==1,
            "tails_sent":count,"last_tail_ms":duration,"tone_word":tone,"control_word":control,
            "mute_word":mute,"restored_mute_word":saved,"setup_errors":errors,"cutoff_write_errors":cutoff,
            "total_rf_limit_ms":limit}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port",default="COM5")
    parser.add_argument("--kernel",choices=("radio-0.7","radio-0.7.1","radio-0.7.2","radio-0.8"),default="radio-0.8")
    parser.add_argument("--expected-power",choices=POWER_NAMES)
    parser.add_argument("--after-test",action="store_true")
    parser.add_argument("--expected-transmissions",type=int,default=2)
    parser.add_argument("--expect-timeout",action="store_true")
    parser.add_argument("--expected-tail",choices=("on","off"),default="on")
    args=parser.parse_args()
    if args.expect_timeout and not args.after_test: parser.error("--expect-timeout requires --after-test")
    if args.kernel=="radio-0.8" and args.after_test and args.expected_power is None:
        parser.error("Power tests require --expected-power")
    if args.kernel!="radio-0.8" and args.expected_power not in (None,"low"):
        parser.error("Earlier kernels force Low power")
    report={"success":False,"read_only":True,"pc_keys_transmitter":False}
    try:
        with serial.Serial(args.port,115200,timeout=3,write_timeout=5) as port:
            reader=pro.Reader(port)
            connect_diagnostic(reader)
            try:
                report["clock"]=parse_clock(reader.request(0x48))
                if report["clock"]["status"] != 0:
                    raise RuntimeError("Resolve clock fallback before normal-PTT validation")
                report["hardware"]=reader.status()
                report["info"]=info=parse_info(reader.request(0x54))
                if info["version"]!=(3 if args.kernel=="radio-0.8" else 2):
                    raise RuntimeError("PTT diagnostic differs from selected kernel")
                if args.kernel=="radio-0.8":
                    profile=parse_profile(reader.request(0x51))
                    if (not profile["valid"] or profile["frequency_hz"]!=462650000
                            or profile["words"]!=list(PA_WORDS) or profile["targets"]!=[119,171,248]):
                        raise RuntimeError("Factory power preview differs from reviewed test targets")
                    report["power_profile"]=profile
                    if args.expected_power is not None and info["selected_power"]!=args.expected_power:
                        raise RuntimeError("Selected power differs from requested test")
                report["mic"]=mic=parse_mic(reader.request(0x54,1))
                if args.kernel in ("radio-0.7.1","radio-0.7.2","radio-0.8"):
                    report["tail"]=parse_tail(reader.request(0x54,2))
                    expected_version=1 if args.kernel=="radio-0.7.1" else 2
                    if report["tail"]["version"]!=expected_version:
                        raise RuntimeError("Tail diagnostic version differs from selected kernel")
                report["ptt"]=parse_ptt(reader.request(0x4b,1))
                debug=reader.request(0x55)
                if len(debug)!=36 or debug[:4]!=b"RFT1": raise RuntimeError("Missing RF audio readbacks")
                report["rf_debug"]={"fault_stage":debug[4],"mic_word":struct.unpack_from("<H",debug,6)[0],
                    "deviation_word":struct.unpack_from("<H",debug,8)[0],
                    "pa_word":struct.unpack_from("<H",debug,12)[0],"state":struct.unpack_from("<H",debug,14)[0],
                    "actual_frequency_word":struct.unpack_from("<I",debug,16)[0],
                    "expected_frequency_word":struct.unpack_from("<I",debug,20)[0]}
                settings=reader.request(0x52,0x9000)
                report["band_lock"]=settings[29]
                if info["active"] or info["raw_ptt"] or info["qualified_ptt"]:
                    raise RuntimeError("Release PTT before checking results")
                if args.after_test:
                    expected_pa=PA_WORDS[POWER_NAMES.index(args.expected_power or "low")]
                    if args.kernel=="radio-0.8" and info["last_power"]!=args.expected_power:
                        raise RuntimeError("Last TX used a different power level")
                    if (info["transmissions"]!=args.expected_transmissions or info["last_pa_word"]!=expected_pa
                            or not 50<=info["last_duration_ms"]<=3100 or info["stop_reason"] not in (1,2)
                            or info["stop_write_errors"] or report["rf_debug"]["fault_stage"]
                            or report["rf_debug"]["pa_word"]!=expected_pa
                            or report["rf_debug"]["actual_frequency_word"]!=46265000
                            or report["rf_debug"]["expected_frequency_word"]!=46265000
                            or not mic["wide_fm"] or mic["tx_inhibit"]
                            or report["rf_debug"]["mic_word"]!=0xe960|mic["mic_step"]):
                        raise RuntimeError("Repeated physical-PTT check did not pass")
                    if args.expect_timeout:
                        if info["stop_reason"]!=2 or not 2850<=info["last_duration_ms"]<=3100:
                            raise RuntimeError("Original three-second cutoff was not confirmed")
                    elif args.kernel in ("radio-0.7.1","radio-0.7.2","radio-0.8"):
                        tail=report["tail"]
                        if args.expected_tail=="off":
                            if tail["enabled"] or tail["active"] or tail["tails_sent"] or tail["setup_errors"] or tail["cutoff_write_errors"]:
                                raise RuntimeError("Disabled-tail baseline differs")
                        elif (not tail["enabled"] or tail["active"] or tail["tails_sent"]!=args.expected_transmissions
                                or not 250<=tail["last_tail_ms"]<=350 or tail["factory_gain"]!=0x45
                                or tail["setup_errors"] or tail["cutoff_write_errors"] or info["stop_reason"]!=1):
                            raise RuntimeError("Release-tail setup/readback/timing did not pass")
                report["success"]=True
            finally:
                reader.request(0x45)
    finally:
        root=Path(__file__).resolve().parent.parent
        suffix="after-test" if args.after_test else "status"
        (root/"artifacts"/args.kernel/f"low_ptt_{suffix}_report.json").write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps(report,indent=2))

if __name__ == "__main__": main()
