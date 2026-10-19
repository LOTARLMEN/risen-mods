#pragma once
#include <cstring>
#include <cstdlib>

// The host and payload share a flat JSON protocol, with bounded strings and no extra fields.
// Parse before dispatch so strings inside args cannot masquerade as host commands.
struct LiveRequest {
    char cmd[32]{};
    char args[8][64]{};
    int count=0;
};

namespace LiveJson {
inline void Space(const char*& p) {while(*p==' '||*p=='\t'||*p=='\r'||*p=='\n')++p;}
inline bool Hex4(const char*& p,unsigned& n) {
    n=0;
    for(int i=0;i<4;++i) {
        unsigned c=static_cast<unsigned char>(*p);
        unsigned digit=c>='0'&&c<='9'?c-'0':c>='a'&&c<='f'?c-'a'+10:c>='A'&&c<='F'?c-'A'+10:16;
        if(digit==16)return false;
        n=n*16+digit;++p;
    }
    return true;
}
inline bool String(const char*& p,char* out,size_t size) {
    Space(p);if(*p!='"')return false;++p;
    size_t used=0;
    auto append=[&](unsigned c){if(!c||used+1>=size)return false;out[used++]=static_cast<char>(c);return true;};
    while(*p&&*p!='"') {
        unsigned c=static_cast<unsigned char>(*p++);
        if(c<0x20)return false;
        if(c=='\\') {
            c=static_cast<unsigned char>(*p);if(!c)return false;++p;
            switch(c) {
            case '"':case '\\':case '/':break;
            case 'b':c='\b';break;case 'f':c='\f';break;case 'n':c='\n';break;
            case 'r':c='\r';break;case 't':c='\t';break;
            case 'u': {
                if(!Hex4(p,c)||!c)return false;
                if(c>=0xd800&&c<=0xdbff) {
                    if(*p++!='\\'||*p++!='u')return false;
                    unsigned low;if(!Hex4(p,low)||low<0xdc00||low>0xdfff)return false;
                    c=0x10000+((c-0xd800)<<10)+(low-0xdc00);
                } else if(c>=0xdc00&&c<=0xdfff)return false;
                if(c>=0x10000) {if(!append(0xf0|(c>>18))||!append(0x80|((c>>12)&63)))return false;}
                else if(c>=0x800) {if(!append(0xe0|(c>>12)))return false;}
                if(c>=0x80) {
                    if(c<0x800) {if(!append(0xc0|(c>>6)))return false;}
                    else if(!append(0x80|((c>>6)&63)))return false;
                    c=0x80|(c&63);
                }
                break;
            }
            default:return false;
            }
        }
        if(!append(c))return false;
    }
    if(*p!='"')return false;++p;out[used]=0;return true;
}
inline bool Parse(const char* p,LiveRequest& r) {
    r=LiveRequest{};Space(p);if(*p!='{')return false;++p;
    bool command=false,arguments=false;
    for(;;) {
        char key[16];if(!String(p,key,sizeof(key)))return false;
        Space(p);if(*p!=':')return false;++p;
        if(!strcmp(key,"cmd")) {
            if(command||!String(p,r.cmd,sizeof(r.cmd))||!r.cmd[0])return false;
            command=true;
        } else if(!strcmp(key,"args")) {
            if(arguments)return false;arguments=true;
            Space(p);if(*p!='[')return false;++p;Space(p);
            if(*p!=']')for(;;) {
                if(r.count==8||!String(p,r.args[r.count],sizeof(r.args[0])))return false;
                ++r.count;Space(p);if(*p!=',')break;++p;
            }
            if(*p!=']')return false;++p;
        } else return false;
        Space(p);if(*p!=',')break;++p;
    }
    if(*p!='}')return false;++p;Space(p);return command&&!*p;
}
inline bool FrameWidth(const LiveRequest& r,unsigned& width) {
    width=960;if(!r.count)return true;
    if(r.count!=2||strcmp(r.args[0],"--width"))return false;
    const char* p=r.args[1];if(!*p)return false;
    for(;*p;++p)if(*p<'0'||*p>'9')return false;
    char* end;unsigned long n=strtoul(r.args[1],&end,10);
    if(*end||n<64||n>2560)return false;
    width=static_cast<unsigned>(n);return true;
}
}
