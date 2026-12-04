#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>
#include <sys/stat.h>
#include <webp/demux.h>
#include <opus/opus.h>
#include <opus/opusfile.h>

// Input is an authenticated downloaded attachment in a private directory.
// Output uses straight RGBA; caller frees with zfl_codec_free.
void zfl_codec_free(void *p){free(p);}
int zfl_webp_first_rgba(const uint8_t *bytes,size_t n,uint8_t **out,int *w,int *h){
    if(!bytes||!out||!w||!h||!n||n>4u*1024u*1024u)return 0;
    *out=NULL;*w=0;*h=0;
    WebPBitstreamFeatures f;
    if(WebPGetFeatures(bytes,n,&f)!=VP8_STATUS_OK||f.width<1||f.height<1||
       f.width>2048||f.height>2048||(uint64_t)f.width*f.height>1024u*1024u)return 0;
    WebPData data={bytes,n};
    WebPAnimDecoderOptions options;
    if(!WebPAnimDecoderOptionsInit(&options))return 0;
    options.color_mode=MODE_RGBA;options.use_threads=0;
    WebPAnimDecoder *decoder=WebPAnimDecoderNew(&data,&options);
    if(!decoder)return 0;
    WebPAnimInfo info;
    uint8_t *frame=NULL;int stamp=0,ok=0;
    if(WebPAnimDecoderGetInfo(decoder,&info)&&info.canvas_width==(uint32_t)f.width&&
       info.canvas_height==(uint32_t)f.height&&WebPAnimDecoderGetNext(decoder,&frame,&stamp)&&frame){
        size_t size=(size_t)f.width*f.height*4;
        uint8_t *copy=malloc(size);
        if(copy){memcpy(copy,frame,size);*out=copy;*w=f.width;*h=f.height;ok=1;}
    }
    WebPAnimDecoderDelete(decoder);
    return ok;
}
static void le16(uint8_t *p,uint16_t v){p[0]=(uint8_t)v;p[1]=(uint8_t)(v>>8);}
static void le32(uint8_t *p,uint32_t v){le16(p,(uint16_t)v);le16(p+2,(uint16_t)(v>>16));}
static int wav_header(FILE *file,uint32_t bytes,unsigned channels){
    uint8_t h[44]={0};
    memcpy(h,"RIFF",4);le32(h+4,36+bytes);memcpy(h+8,"WAVEfmt ",8);
    le32(h+16,16);le16(h+20,1);le16(h+22,channels);le32(h+24,48000);
    le32(h+28,48000*channels*2);le16(h+32,channels*2);le16(h+34,16);
    memcpy(h+36,"data",4);le32(h+40,bytes);
    return fseek(file,0,SEEK_SET)==0&&fwrite(h,1,sizeof(h),file)==sizeof(h);
}
// Decode 10 minutes maximum, mono/stereo, 48 kHz PCM. No whole-file PCM buffer.
// Reject chained streams and partial/corrupt output. Never overwrite a file.
int zfl_opus_to_wav(const char *input,const char *output){
    if(!input||!output)return 0;
    struct stat s;
    if(lstat(input,&s)||!S_ISREG(s.st_mode)||s.st_size<=0||s.st_size>32*1024*1024)return 0;
    int err=0;OggOpusFile *of=op_open_file(input,&err);
    if(!of)return 0;
    const OpusHead *head=op_head(of,0);
    int channels=head?head->channel_count:0;
    ogg_int64_t total=op_pcm_total(of,-1);
    if(op_link_count(of)!=1||(channels!=1&&channels!=2)||total<=0||total>48000LL*600){
        op_free(of);return 0;
    }
    int fd=open(output,O_WRONLY|O_CREAT|O_EXCL|O_NOFOLLOW,0600);
    if(fd<0){op_free(of);return 0;}
    FILE *f=fdopen(fd,"wb");
    if(!f){close(fd);unlink(output);op_free(of);return 0;}
    opus_int16 pcm[4096];uint8_t encoded[sizeof(pcm)];
    uint64_t frames=0;int ok=wav_header(f,0,(unsigned)channels);
    while(ok){
        int li=-1,n=op_read(of,pcm,4096,&li);
        if(n==0)break;
        if(n<0||li!=0||n>4096/channels||frames+(uint64_t)n>(uint64_t)total){ok=0;break;}
        size_t samples=(size_t)n*channels;
        for(size_t i=0;i<samples;i++)le16(encoded+2*i,(uint16_t)pcm[i]);
        if(fwrite(encoded,2,samples,f)!=samples){ok=0;break;}
        frames+=(uint64_t)n;
    }
    if(frames!=(uint64_t)total)ok=0;
    if(ok)ok=wav_header(f,(uint32_t)(frames*channels*2),(unsigned)channels)&&fflush(f)==0;
    if(fclose(f)!=0)ok=0;
    op_free(of);
    if(!ok)unlink(output);
    return ok;
}


// Keep one decoder and at most one copied frame outside it. The caller
// retains the immutable compressed data until close. Timestamps are cumulative.
typedef struct {
    WebPAnimDecoder *decoder;
    int width,height;
    int previous;
} ZFLWebPAnimation;

void *zfl_webp_animation_open(const uint8_t *bytes,size_t n,int *w,int *h){
    if(!bytes||!w||!h||!n||n>4u*1024u*1024u)return NULL;
    WebPBitstreamFeatures f;
    if(WebPGetFeatures(bytes,n,&f)!=VP8_STATUS_OK||!f.has_animation||
       f.width<1||f.height<1||f.width>1024||f.height>1024||
       (uint64_t)f.width*f.height>1024u*1024u)return NULL;
    WebPData data={bytes,n};
    WebPAnimDecoderOptions options;
    if(!WebPAnimDecoderOptionsInit(&options))return NULL;
    options.color_mode=MODE_RGBA;options.use_threads=0;
    WebPAnimDecoder *decoder=WebPAnimDecoderNew(&data,&options);
    if(!decoder)return NULL;
    WebPAnimInfo info;
    if(!WebPAnimDecoderGetInfo(decoder,&info)||info.canvas_width!=(uint32_t)f.width||
       info.canvas_height!=(uint32_t)f.height||info.frame_count<2||info.frame_count>300){
        WebPAnimDecoderDelete(decoder);return NULL;
    }
    ZFLWebPAnimation *a=calloc(1,sizeof(*a));
    if(!a){WebPAnimDecoderDelete(decoder);return NULL;}
    a->decoder=decoder;a->width=f.width;a->height=f.height;
    *w=f.width;*h=f.height;return a;
}
int zfl_webp_animation_next(void *handle,uint8_t **out,int *delay_ms){
    ZFLWebPAnimation *a=handle;
    if(!a||!out||!delay_ms)return 0;
    *out=NULL;*delay_ms=0;
    if(!WebPAnimDecoderHasMoreFrames(a->decoder)){
        WebPAnimDecoderReset(a->decoder);a->previous=0;
    }
    uint8_t *frame=NULL;int stamp=0;
    if(!WebPAnimDecoderGetNext(a->decoder,&frame,&stamp)||!frame||stamp<a->previous)return 0;
    int delta=stamp-a->previous;a->previous=stamp;
    size_t size=(size_t)a->width*a->height*4;
    uint8_t *copy=malloc(size);
    if(!copy)return 0;
    memcpy(copy,frame,size);*out=copy;
    // Keep decode/display work bounded on old hardware.
    *delay_ms=delta<50?50:(delta>10000?10000:delta);
    return 1;
}
void zfl_webp_animation_close(void *handle){
    ZFLWebPAnimation *a=handle;
    if(a){WebPAnimDecoderDelete(a->decoder);free(a);}
}

void *zfl_voip_opus_encoder_create(int sample_rate,int channels){
    if((sample_rate!=16000&&sample_rate!=48000)||(channels!=1&&channels!=2))return NULL;
    int err=0;
    OpusEncoder *enc=opus_encoder_create((opus_int32)sample_rate,channels,OPUS_APPLICATION_VOIP,&err);
    if(!enc||err!=OPUS_OK)return NULL;
    opus_encoder_ctl(enc,OPUS_SET_BITRATE(24000));
    opus_encoder_ctl(enc,OPUS_SET_COMPLEXITY(5));
    return enc;
}

int32_t zfl_voip_opus_encode(void *enc,const int16_t *pcm,int frame_samples,uint8_t *out,int32_t max_bytes){
    if(!enc||!pcm||!out||frame_samples<=0||frame_samples>2880||max_bytes<=0||max_bytes>4096)return -1;
    opus_int32 n=opus_encode((OpusEncoder*)enc,(const opus_int16*)pcm,frame_samples,(unsigned char*)out,(opus_int32)max_bytes);
    return (n>0)?(int32_t)n:-1;
}

void *zfl_voip_opus_decoder_create(int sample_rate,int channels){
    if((sample_rate!=16000&&sample_rate!=48000)||(channels!=1&&channels!=2))return NULL;
    int err=0;
    OpusDecoder *dec=opus_decoder_create((opus_int32)sample_rate,channels,&err);
    if(!dec||err!=OPUS_OK)return NULL;
    return dec;
}

int32_t zfl_voip_opus_decode(void *dec,const uint8_t *packet,int32_t len,int16_t *pcm_out,int max_frame_samples){
    if(!dec||!pcm_out||max_frame_samples<=0||max_frame_samples>2880)return -1;
    if((!packet&&len!=0)||len<0||len>4096)return -1;
    int n=opus_decode((OpusDecoder*)dec,(const unsigned char*)packet,(opus_int32)len,(opus_int16*)pcm_out,max_frame_samples,0);
    return (n>0)?(int32_t)n:-1;
}

void zfl_voip_opus_destroy(void *enc,void *dec){
    if(enc)opus_encoder_destroy((OpusEncoder*)enc);
    if(dec)opus_decoder_destroy((OpusDecoder*)dec);
}

static uint32_t zfl_ogg_crc(const uint8_t *data,size_t len){
    uint32_t crc=0;
    for(size_t i=0;i<len;i++){
        crc^=((uint32_t)data[i])<<24;
        for(int b=0;b<8;b++){
            if(crc&0x80000000u)crc=(crc<<1)^0x04c11db7u;
            else crc<<=1;
        }
    }
    return crc;
}

static int zfl_ogg_write_page(FILE *fp,uint8_t header_type,uint64_t granule,uint32_t serial,
        uint32_t seq,const uint8_t *payload,size_t len){
    if(len>65025)return 0;
    uint8_t nseg=(uint8_t)(len/255u+1u);
    if(len>0&&(len%255u)==0){/* per Ogg spec, final lacing <255 terminates packet */}
    uint8_t hdr[27+255];
    memcpy(hdr,"OggS",4);
    hdr[4]=0;
    hdr[5]=header_type;
    for(int i=0;i<8;i++)hdr[6+i]=(uint8_t)((granule>>(8*i))&0xffu);
    for(int i=0;i<4;i++)hdr[14+i]=(uint8_t)((serial>>(8*i))&0xffu);
    for(int i=0;i<4;i++)hdr[18+i]=(uint8_t)((seq>>(8*i))&0xffu);
    hdr[22]=hdr[23]=hdr[24]=hdr[25]=0;
    hdr[26]=nseg;
    size_t rem=len;
    for(uint8_t s=0;s+1<nseg;s++){hdr[27+s]=255;rem-=255;}
    hdr[27+nseg-1]=(uint8_t)rem;
    size_t hdr_len=(size_t)(27+nseg);
    uint8_t *page=malloc(hdr_len+len);
    if(!page)return 0;
    memcpy(page,hdr,hdr_len);
    if(len>0)memcpy(page+hdr_len,payload,len);
    uint32_t crc=zfl_ogg_crc(page,hdr_len+len);
    page[22]=(uint8_t)(crc&0xffu);
    page[23]=(uint8_t)((crc>>8)&0xffu);
    page[24]=(uint8_t)((crc>>16)&0xffu);
    page[25]=(uint8_t)((crc>>24)&0xffu);
    size_t wrote=fwrite(page,1,hdr_len+len,fp);
    free(page);
    return wrote==hdr_len+len;
}

int zfl_pcm16_to_ogg_opus(const int16_t *pcm,size_t sample_count,int sample_rate,const char *out_path){
    if(!pcm||!out_path||sample_count==0||sample_count>16000u*600u)return 0;
    if(sample_rate!=16000&&sample_rate!=48000)return 0;
    int err=0;
    OpusEncoder *enc=opus_encoder_create((opus_int32)sample_rate,1,OPUS_APPLICATION_VOIP,&err);
    if(!enc||err!=OPUS_OK)return 0;
    opus_encoder_ctl(enc,OPUS_SET_BITRATE(24000));
    opus_int32 skip=0;
    opus_encoder_ctl(enc,OPUS_GET_LOOKAHEAD(&skip));
    if(skip<0)skip=312;
    int preskip48=(sample_rate==16000)?(skip*3):skip;
    int fd=open(out_path,O_WRONLY|O_CREAT|O_EXCL,0600);
    if(fd<0){opus_encoder_destroy(enc);return 0;}
    FILE *fp=fdopen(fd,"wb");
    if(!fp){close(fd);unlink(out_path);opus_encoder_destroy(enc);return 0;}
    uint32_t serial=0x5a464c31u,seq=0;
    uint8_t head[19]={'O','p','u','s','H','e','a','d',1,1,(uint8_t)(preskip48&0xff),(uint8_t)((preskip48>>8)&0xff),
        (uint8_t)(sample_rate&0xff),(uint8_t)((sample_rate>>8)&0xff),(uint8_t)((sample_rate>>16)&0xff),(uint8_t)((sample_rate>>24)&0xff),0,0,0};
    uint8_t tags[23]={'O','p','u','s','T','a','g','s',7,0,0,0,'Z','a','p','F','a','s','t',0,0,0,0};
    int ok=zfl_ogg_write_page(fp,0x02,0,serial,seq++,head,sizeof(head))
         &&zfl_ogg_write_page(fp,0x00,0,serial,seq++,tags,sizeof(tags));
    int frame_samples=(sample_rate==16000)?320:960;
    uint64_t granule=0;
    int16_t *frame=calloc((size_t)frame_samples,sizeof(int16_t));
    uint8_t pkt[1276];
    if(!frame)ok=0;
    size_t total_in=sample_count+(size_t)skip;
    for(size_t pos=0;ok&&pos<total_in;pos+=(size_t)frame_samples){
        memset(frame,0,(size_t)frame_samples*sizeof(int16_t));
        if(pos<sample_count){
            size_t take=sample_count-pos;
            if(take>(size_t)frame_samples)take=(size_t)frame_samples;
            memcpy(frame,pcm+pos,take*sizeof(int16_t));
        }
        opus_int32 n=opus_encode(enc,(const opus_int16*)frame,frame_samples,pkt,(opus_int32)sizeof(pkt));
        if(n<=0){ok=0;break;}
        granule+=(uint64_t)(frame_samples*(48000/sample_rate));
        int is_last=(pos+(size_t)frame_samples>=total_in);
        if(is_last)granule=(uint64_t)(sample_count*(48000u/(unsigned)sample_rate))+(uint64_t)preskip48;
        ok=zfl_ogg_write_page(fp,is_last?0x04:0x00,granule,serial,seq++,pkt,(size_t)n);
    }
    free(frame);
    opus_encoder_destroy(enc);
    if(fclose(fp)!=0)ok=0;
    if(!ok)unlink(out_path);
    return ok;
}

static size_t zfl_h264_find_start_code(const uint8_t *buf,size_t len,size_t pos,size_t *sc_len){
    while(pos+3<=len){
        if(buf[pos]==0&&buf[pos+1]==0){
            if(buf[pos+2]==1){*sc_len=3;return pos;}
            if(pos+4<=len&&buf[pos+2]==0&&buf[pos+3]==1){*sc_len=4;return pos;}
        }
        pos++;
    }
    return len;
}

int zfl_h264_annexb_to_avcc(
    const uint8_t *annexb,size_t annexb_len,
    uint8_t *avcc_out,size_t avcc_cap,size_t *avcc_len_out,
    uint8_t *sps_out,size_t sps_cap,size_t *sps_len_out,
    uint8_t *pps_out,size_t pps_cap,size_t *pps_len_out,
    uint32_t *out_flags
){
    if(!annexb||annexb_len<4||annexb_len>1024u*1024u||
       !avcc_out||!avcc_len_out||!sps_out||!sps_len_out||!pps_out||!pps_len_out||!out_flags){
        return 0;
    }
    *avcc_len_out=0;
    *sps_len_out=0;
    *pps_len_out=0;
    *out_flags=0;

    size_t sc_len=0;
    size_t first_sc=zfl_h264_find_start_code(annexb,annexb_len,0,&sc_len);
    if(first_sc>=annexb_len)return 0;
    for(size_t i=0;i<first_sc;i++){
        if(annexb[i]!=0)return 0;
    }

    size_t pos=first_sc+sc_len;
    size_t avcc_pos=0;
    int saw_nal=0;
    while(pos<=annexb_len){
        if(pos==annexb_len)return 0;
        size_t next_sc_len=0;
        size_t next_sc=zfl_h264_find_start_code(annexb,annexb_len,pos,&next_sc_len);
        size_t nal_end=next_sc;
        if(next_sc<annexb_len){
            while(nal_end>pos&&annexb[nal_end-1]==0)nal_end--;
        }
        if(nal_end<=pos)return 0;
        size_t nal_len=nal_end-pos;
        uint8_t hdr=annexb[pos];
        if((hdr&0x80u)!=0)return 0;
        uint8_t nal_type=(uint8_t)(hdr&0x1Fu);
        saw_nal=1;
        if(nal_type==7){
            if(nal_len<4||nal_len>sps_cap)return 0;
            memcpy(sps_out,annexb+pos,nal_len);
            *sps_len_out=nal_len;
            *out_flags|=4u;
        }else if(nal_type==8){
            if(nal_len<2||nal_len>pps_cap)return 0;
            memcpy(pps_out,annexb+pos,nal_len);
            *pps_len_out=nal_len;
            *out_flags|=8u;
        }else if(nal_type>=1&&nal_type<=5){
            if(nal_len>0xFFFFFFFFu||nal_len>avcc_cap||4u>avcc_cap-nal_len||avcc_pos>avcc_cap-4u-nal_len){
                return 0;
            }
            avcc_out[avcc_pos]=(uint8_t)((nal_len>>24)&0xFFu);
            avcc_out[avcc_pos+1]=(uint8_t)((nal_len>>16)&0xFFu);
            avcc_out[avcc_pos+2]=(uint8_t)((nal_len>>8)&0xFFu);
            avcc_out[avcc_pos+3]=(uint8_t)(nal_len&0xFFu);
            memcpy(avcc_out+avcc_pos+4,annexb+pos,nal_len);
            avcc_pos+=4u+nal_len;
            *out_flags|=2u;
            if(nal_type==5)*out_flags|=1u;
        }
        if(next_sc>=annexb_len)break;
        pos=next_sc+next_sc_len;
    }
    if(!saw_nal)return 0;
    *avcc_len_out=avcc_pos;
    return 1;
}

int zfl_avcc_to_annexb(
    const uint8_t *sps,size_t sps_len,
    const uint8_t *pps,size_t pps_len,
    const uint8_t *avcc,size_t avcc_len,
    uint8_t *annexb_out,size_t annexb_cap,size_t *annexb_len_out
){
    if(!avcc||avcc_len<4||!annexb_out||!annexb_len_out)return 0;
    *annexb_len_out=0;
    size_t out_pos=0;
    static const uint8_t sc[4]={0,0,0,1};
    if((sps&&sps_len==0)||(!sps&&sps_len>0)||(pps&&pps_len==0)||(!pps&&pps_len>0))return 0;
    if(sps&&sps_len>0){
        if(sps_len>annexb_cap||4u>annexb_cap-sps_len||out_pos>annexb_cap-4u-sps_len)return 0;
        memcpy(annexb_out+out_pos,sc,4);out_pos+=4;
        memcpy(annexb_out+out_pos,sps,sps_len);out_pos+=sps_len;
    }
    if(pps&&pps_len>0){
        if(pps_len>annexb_cap||4u>annexb_cap-pps_len||out_pos>annexb_cap-4u-pps_len)return 0;
        memcpy(annexb_out+out_pos,sc,4);out_pos+=4;
        memcpy(annexb_out+out_pos,pps,pps_len);out_pos+=pps_len;
    }
    size_t pos=0;
    int count=0;
    while(pos<avcc_len){
        if(avcc_len-pos<4u)return 0;
        uint32_t nal_len=((uint32_t)avcc[pos]<<24)|((uint32_t)avcc[pos+1]<<16)|((uint32_t)avcc[pos+2]<<8)|(uint32_t)avcc[pos+3];
        pos+=4;
        if(nal_len==0||(size_t)nal_len>avcc_len-pos)return 0;
        if((size_t)nal_len>annexb_cap||4u>annexb_cap-(size_t)nal_len||out_pos>annexb_cap-4u-(size_t)nal_len)return 0;
        memcpy(annexb_out+out_pos,sc,4);out_pos+=4;
        memcpy(annexb_out+out_pos,avcc+pos,(size_t)nal_len);out_pos+=(size_t)nal_len;
        pos+=(size_t)nal_len;
        count++;
    }
    if(count==0)return 0;
    *annexb_len_out=out_pos;
    return 1;
}


