#pragma once
#include <string>
#include <cstdio>
#include <cstring>
#include <type_traits>
#include <vector>
class wxString {
public:
 std::string s;
 wxString() = default;
 wxString(const char* p):s(p?p:""){}
 wxString(const std::string& v):s(v){}
 const std::string& str() const { return s; }
 const char* c_str() const { return s.c_str(); }
 bool empty() const { return s.empty(); }
 wxString& operator+=(const wxString& o){s+=o.s;return *this;}
 wxString& operator+=(const char* o){s+=o?o:"";return *this;}
 wxString& operator+=(const std::string& o){s+=o;return *this;}
 bool operator!=(const char* o) const {return s!=(o?o:"");}
 bool operator==(const wxString& o) const {return s==o.s;}
 bool operator==(const char* o) const {return s==(o?o:"");}
 bool operator!=(const wxString& o) const {return s!=o.s;}
 static const char* cstr(const std::string& v){ return v.c_str(); }
 static wxString FromUTF8(const char* p){ return wxString(p?p:""); }
 static wxString FromUTF8(const std::string& v){ return wxString(v); }
 static const char* cstr(const wxString& v){ return v.s.c_str(); }
 static const char* cstr(const char* v){ return v?v:""; }
 template<typename... A> static wxString Format(const char* fmt, A... a){
   std::string out; const char* p=fmt?fmt:""; format_impl(out,p,a...); return wxString(out);
 }
 template<typename... A> static wxString Format(const wxString& fmt, A... a){ return Format(fmt.s.c_str(), a...); }
private:
 template<typename T> static void format_one(std::string& out, const char*& p, const T& arg){
   while(*p){ if(*p!='%'){ out+=*p++; continue; }
     if(p[1]=='%'){ out+='%'; p+=2; return; }
     const char* start=p; ++p; while(*p && !std::strchr("diuoxXfFeEgGaAcsp", *p)) ++p;
     if(!*p){ out.append(start,p-start); return; }
     char spec=*p; ++p; char fmt[64]; size_t n=(size_t)(p-start); if(n>=sizeof(fmt)) n=sizeof(fmt)-1; std::memcpy(fmt,start,n); fmt[n]='\0';
     char buf[512];
     if constexpr (std::is_arithmetic_v<T>) {
       if(spec=='f'||spec=='F'||spec=='e'||spec=='E'||spec=='g'||spec=='G'||spec=='a'||spec=='A'){ std::snprintf(buf,sizeof(buf),fmt,(double)arg); }
       else if(spec=='o'||spec=='x'||spec=='X'||spec=='u'){ std::snprintf(buf,sizeof(buf),fmt,(unsigned long long)arg); }
       else { std::snprintf(buf,sizeof(buf),fmt,(long long)arg); }
     } else {
       std::snprintf(buf,sizeof(buf),fmt,cstr(arg));
     }
     out+=buf; return;
   }
 }
 static void format_rest(std::string& out, const char*& p){ if(p) out+=p; p=nullptr; }
 template<typename T, typename... Rest> static void format_rest(std::string& out, const char*& p, const T& arg, const Rest&... rest){
   format_one(out,p,arg); format_rest(out,p,rest...);
 }
 template<typename... A> static void format_impl(std::string& out, const char*& p, A... a){ format_rest(out,p,a...); }
};
inline wxString operator+(const char* a, const wxString& b){ return wxString(std::string(a?a:"")+b.s); }
inline wxString operator+(const wxString& a, const char* b){ return wxString(a.s+std::string(b?b:"")); }
inline wxString operator+(const wxString& a, const wxString& b){ return wxString(a.s+b.s); }

struct wxArrayString { std::vector<wxString> items; void Add(const wxString& s){items.push_back(s);} };
struct ComboBox {
    std::vector<wxString> items;
    void Clear() { items.clear(); }
    void Append(const wxString& label, int = 0, void* = nullptr) { items.push_back(label); }
    int GetCount() const { return (int)items.size(); }
};
struct wxWindowUpdateLocker { template<typename T> explicit wxWindowUpdateLocker(T*) {} };
inline constexpr int wxNullBitmap = 0;
