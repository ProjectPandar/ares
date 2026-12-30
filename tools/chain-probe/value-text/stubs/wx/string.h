#pragma once
#include <string>
#include <cstdio>
#include <cstring>
#include <cstddef>
#include <type_traits>
#include <wchar.h>
class wxString {
public:
 std::string s;
 static constexpr size_t npos = std::string::npos;
 wxString() = default;
 wxString(const char* p):s(p?p:""){}
 wxString(const std::string& v):s(v){}
 const std::string& str() const { return s; }
 bool empty() const { return s.empty(); }
 size_t length() const { return s.size(); }
 size_t find(char c) const { return s.find(c); }
 size_t find_first_of(const char* chars) const { return s.find_first_of(chars); }
 size_t find_last_not_of(const char* chars) const { return s.find_last_not_of(chars); }
 void erase(size_t pos, size_t n = npos) { if (pos < s.size()) s.erase(pos, n); }
 int compare(const char* o) const { return s.compare(o?o:""); }
 int compare(size_t pos, size_t n, const char* o) const { return s.compare(pos, n, o?o:""); }
 int compare(size_t pos, size_t n, const wxString& o) const { return s.compare(pos, n, o.s); }
 int compare(size_t pos, size_t n, const wchar_t* o) const { std::wstring w(o?o:L""); return s.compare(pos, n, std::string(w.begin(), w.end())); }
 const wchar_t* c_str() const { static thread_local std::wstring w; w.assign(s.begin(), s.end()); return w.c_str(); }
 wxString Left(size_t n) const { return wxString(s.substr(0, n)); }
 void RemoveLast(size_t n = 1) { if (n <= s.size()) s.erase(s.size() - n); }
 wxString& operator=(const char* o){s=o?o:"";return *this;}
 wxString& operator+=(const wxString& o){s+=o.s;return *this;}
 wxString& operator+=(const char* o){s+=o?o:"";return *this;}
 wxString& operator+=(const std::string& o){s+=o;return *this;}
 bool operator!=(const char* o) const {return s!=(o?o:"");}
 bool operator==(const wxString& o) const {return s==o.s;}
 bool operator==(const char* o) const {return s==(o?o:"");}
 bool operator!=(const wxString& o) const {return s!=o.s;}
 static const char* cstr(const std::string& v){ return v.c_str(); }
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
     const char* start=p; ++p; while(*p && !std::strchr("fFeEgGaxXuodis", *p)) ++p;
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
