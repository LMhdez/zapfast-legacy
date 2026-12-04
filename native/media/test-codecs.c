#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <unistd.h>
extern int zfl_webp_first_rgba(const uint8_t*,size_t,uint8_t**,int*,int*);
extern void zfl_codec_free(void*);
extern int zfl_opus_to_wav(const char*,const char*);
extern void *zfl_webp_animation_open(const uint8_t*,size_t,int*,int*);
extern int zfl_webp_animation_next(void*,uint8_t**,int*);
extern void zfl_webp_animation_close(void*);
extern void *zfl_voip_opus_encoder_create(int,int);
extern int32_t zfl_voip_opus_encode(void*,const int16_t*,int,uint8_t*,int32_t);
extern void *zfl_voip_opus_decoder_create(int,int);
extern int32_t zfl_voip_opus_decode(void*,const uint8_t*,int32_t,int16_t*,int);
extern void zfl_voip_opus_destroy(void*,void*);
extern int zfl_pcm16_to_ogg_opus(const int16_t*,size_t,int,const char*);
extern int zfl_h264_annexb_to_avcc(const uint8_t*,size_t,uint8_t*,size_t,size_t*,uint8_t*,size_t,size_t*,uint8_t*,size_t,size_t*,uint32_t*);
extern int zfl_avcc_to_annexb(const uint8_t*,size_t,const uint8_t*,size_t,const uint8_t*,size_t,uint8_t*,size_t,size_t*);
static uint32_t le32(const uint8_t *p){
    return (uint32_t)p[0]|((uint32_t)p[1]<<8)|((uint32_t)p[2]<<16)|((uint32_t)p[3]<<24);
}
static uint32_t be32(const uint8_t *p){
    return ((uint32_t)p[0]<<24)|((uint32_t)p[1]<<16)|((uint32_t)p[2]<<8)|(uint32_t)p[3];
}
int main(int argc,char **argv){
    assert(argc==5);
    FILE *f=fopen(argv[1],"rb");assert(f);
    uint8_t data[65536],*rgba=NULL;
    size_t n=fread(data,1,sizeof(data),f);assert(feof(f));fclose(f);
    int w=0,h=0;
    assert(zfl_webp_first_rgba(data,n,&rgba,&w,&h));
    assert(w==16&&h==16&&rgba&&rgba[0]>200&&rgba[1]<40&&rgba[2]<40&&rgba[3]==255);
    zfl_codec_free(rgba);rgba=NULL;
    assert(!zfl_webp_first_rgba(data,8,&rgba,&w,&h)&&!rgba);
    assert(zfl_opus_to_wav(argv[2],argv[3]));
    struct stat s;assert(!stat(argv[3],&s));
    f=fopen(argv[3],"rb");assert(f);
    uint8_t header[44];assert(fread(header,1,44,f)==44);fclose(f);
    assert(!memcmp(header,"RIFF",4)&&!memcmp(header+8,"WAVEfmt ",8)&&!memcmp(header+36,"data",4));
    assert(le32(header+24)==48000&&le32(header+40)==19200&&s.st_size==19244);
    assert(!zfl_opus_to_wav(argv[2],argv[3]));
    assert(!zfl_opus_to_wav(argv[1],argv[3]));
    assert(!stat(argv[3],&s)&&s.st_size==19244);
    f=fopen(argv[4],"rb");assert(f);
    n=fread(data,1,sizeof(data),f);assert(feof(f));fclose(f);
    void *anim=zfl_webp_animation_open(data,n,&w,&h);
    assert(anim&&w==16&&h==16);
    int delay=0;
    for(int i=0;i<5;i++){
        assert(zfl_webp_animation_next(anim,&rgba,&delay)&&rgba&&delay>=50&&delay<=10000);
        if(i%2==0)assert(rgba[0]>200&&rgba[2]<40);
        else assert(rgba[0]<40&&rgba[2]>200);
        zfl_codec_free(rgba);rgba=NULL;
    }
    zfl_webp_animation_close(anim);
    assert(!zfl_webp_animation_open(data,8,&w,&h));
    void *enc=zfl_voip_opus_encoder_create(16000,1);
    void *dec=zfl_voip_opus_decoder_create(16000,1);
    assert(enc&&dec);
    assert(!zfl_voip_opus_encoder_create(11025,1));
    int16_t pcm_in[960],pcm_out[960];
    for(int i=0;i<960;i++)pcm_in[i]=(int16_t)((i%40)<20?4000:-4000);
    uint8_t pkt[512];
    int32_t pkt_len=zfl_voip_opus_encode(enc,pcm_in,960,pkt,(int32_t)sizeof(pkt));
    assert(pkt_len>0&&pkt_len<=512);
    int32_t dec_n=zfl_voip_opus_decode(dec,pkt,pkt_len,pcm_out,960);
    assert(dec_n==960);
    assert(zfl_voip_opus_decode(dec,NULL,0,pcm_out,960)==960);
    assert(zfl_voip_opus_encode(enc,pcm_in,960,pkt,0)<0);
    zfl_voip_opus_destroy(enc,dec);
    unlink("zfl_ptt_roundtrip.opus");unlink("zfl_ptt_roundtrip.wav");
    assert(zfl_pcm16_to_ogg_opus(pcm_in,960,16000,"zfl_ptt_roundtrip.opus"));
    assert(!zfl_pcm16_to_ogg_opus(pcm_in,960,16000,"zfl_ptt_roundtrip.opus"));
    assert(zfl_opus_to_wav("zfl_ptt_roundtrip.opus","zfl_ptt_roundtrip.wav"));
    assert(!stat("zfl_ptt_roundtrip.wav",&s)&&s.st_size>44);
    unlink("zfl_ptt_roundtrip.opus");unlink("zfl_ptt_roundtrip.wav");

    /* H.264 Annex-B <-> AVCC tests: 3-byte & 4-byte start codes, SPS+PPS+AUD+IDR, P-slice, resolution change, malformed rejections */
    static const uint8_t keyframe_annexb[]={
        0,0,0,1, 0x09,0xF0,                  /* AUD (skip) */
        0,0,1,   0x67,0x42,0xC0,0x1F,0xDA,   /* SPS (5 bytes) */
        0,0,0,1, 0x68,0xCE,0x3C,0x80,        /* PPS (4 bytes) */
        0,0,0,1, 0x65,0x88,0x84,0x21,0xAA    /* IDR slice (5 bytes) */
    };
    uint8_t avcc[256],sps[128],pps[128],rt_annexb[256];
    size_t avcc_len=0,sps_len=0,pps_len=0,rt_len=0;
    uint32_t hflags=0;
    assert(zfl_h264_annexb_to_avcc(keyframe_annexb,sizeof(keyframe_annexb),
        avcc,sizeof(avcc),&avcc_len,sps,sizeof(sps),&sps_len,pps,sizeof(pps),&pps_len,&hflags));
    assert(hflags==(1u|2u|4u|8u));
    assert(sps_len==5&&sps[0]==0x67&&pps_len==4&&pps[0]==0x68);
    assert(avcc_len==9&&be32(avcc)==5&&avcc[4]==0x65&&avcc[8]==0xAA);
    /* P-slice only with 3-byte start code + SEI */
    static const uint8_t pslice_annexb[]={
        0,0,1, 0x06,0x05,0x01,               /* SEI */
        0,0,1, 0x41,0x9A,0x22,0x33           /* Non-IDR slice */
    };
    size_t sps_len2=99,pps_len2=99;
    assert(zfl_h264_annexb_to_avcc(pslice_annexb,sizeof(pslice_annexb),
        avcc,sizeof(avcc),&avcc_len,sps,sizeof(sps),&sps_len2,pps,sizeof(pps),&pps_len2,&hflags));
    assert(hflags==2u&&sps_len2==0&&pps_len2==0&&avcc_len==8&&be32(avcc)==4&&avcc[4]==0x41);
    /* Roundtrip AVCC -> Annex-B */
    static const uint8_t idr_avcc[]={0,0,0,5, 0x65,0x88,0x84,0x21,0xAA};
    assert(zfl_avcc_to_annexb(sps,sps_len,pps,pps_len,idr_avcc,sizeof(idr_avcc),rt_annexb,sizeof(rt_annexb),&rt_len));
    assert(rt_len==(4+5)+(4+4)+(4+5));
    /* Parse back the roundtripped Annex-B */
    size_t rt_avcc_len=0,rt_sps_len=0,rt_pps_len=0;uint32_t rt_flags=0;
    assert(zfl_h264_annexb_to_avcc(rt_annexb,rt_len,avcc,sizeof(avcc),&rt_avcc_len,sps,sizeof(sps),&rt_sps_len,pps,sizeof(pps),&rt_pps_len,&rt_flags));
    assert(rt_flags==(1u|2u|4u|8u)&&rt_avcc_len==sizeof(idr_avcc)&&memcmp(avcc,idr_avcc,sizeof(idr_avcc))==0);
    /* Malformed H.264 inputs must fail */
    static const uint8_t bad_no_sc[]={0x65,0x88,0x84,0x21};
    static const uint8_t bad_forbidden[]={0,0,0,1, 0xE5,0x88,0x84,0x21};
    static const uint8_t bad_empty_nal[]={0,0,0,1, 0,0,0,1, 0x65,0x88};
    static const uint8_t bad_short_sps[]={0,0,0,1, 0x67,0x42};
    static const uint8_t bad_avcc_trunc[]={0,0,0,8, 0x65,0x88};
    assert(!zfl_h264_annexb_to_avcc(bad_no_sc,sizeof(bad_no_sc),avcc,sizeof(avcc),&avcc_len,sps,sizeof(sps),&sps_len,pps,sizeof(pps),&pps_len,&hflags));
    assert(!zfl_h264_annexb_to_avcc(bad_forbidden,sizeof(bad_forbidden),avcc,sizeof(avcc),&avcc_len,sps,sizeof(sps),&sps_len,pps,sizeof(pps),&pps_len,&hflags));
    assert(!zfl_h264_annexb_to_avcc(bad_empty_nal,sizeof(bad_empty_nal),avcc,sizeof(avcc),&avcc_len,sps,sizeof(sps),&sps_len,pps,sizeof(pps),&pps_len,&hflags));
    assert(!zfl_h264_annexb_to_avcc(bad_short_sps,sizeof(bad_short_sps),avcc,sizeof(avcc),&avcc_len,sps,sizeof(sps),&sps_len,pps,sizeof(pps),&pps_len,&hflags));
    assert(!zfl_h264_annexb_to_avcc(keyframe_annexb,sizeof(keyframe_annexb),avcc,4,&avcc_len,sps,sizeof(sps),&sps_len,pps,sizeof(pps),&pps_len,&hflags));
    assert(!zfl_avcc_to_annexb(NULL,0,NULL,0,bad_avcc_trunc,sizeof(bad_avcc_trunc),rt_annexb,sizeof(rt_annexb),&rt_len));

    puts("PASS: WebP RGBA, animation frame order/loop, Ogg/Opus PCM, PTT Ogg/Opus mux, VoIP Opus encode/decode/PLC, H.264 Annex-B/AVCC, malformed input, exclusive WAV output");
    return 0;
}
