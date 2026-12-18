#include "../rt6_analytic_cylinder_probe.h"
#include <cassert>
#include <cmath>
#include <vector>
#include <cstdint>
#include <iostream>
static constexpr double PI=3.14159265358979323846;
static void testCylinder(uint32_t n,float cx,float cy){
 std::vector<float> v;std::vector<uint32_t> indices;
 for(float z:{-7.0f,7.0f})for(uint32_t i=0;i<n;i++){
  const double a=2.*PI*double(i)/double(n);
  v.push_back(cx+float(10.*std::cos(a)));v.push_back(cy+float(10.*std::sin(a)));v.push_back(z);
 }
 const uint32_t bottom=2*n,top=bottom+1;
 for(float z:{-7.0f,7.0f}){v.push_back(cx);v.push_back(cy);v.push_back(z);}
 for(uint32_t i=0;i<n;i++){
  const uint32_t j=(i+1)%n;
  const uint32_t tri[][3]={{i,j,j+n},{i,j+n,i+n},{bottom,j,i},{top,i+n,j+n}};
  for(const auto& t:tri)for(uint32_t x:t)indices.push_back(x);
 }
 const auto yes=rw_rt6_analytic_cylinder::detect(v.data(),uint32_t(v.size()/3),indices.data(),uint32_t(indices.size()));
 assert(yes.valid);assert(std::abs(yes.cx-cx)<0.001f);assert(std::abs(yes.cy-cy)<0.001f);
 // A cone/frustum's top ring radius differs; it must NOT be tagged.
 for(uint32_t i=n;i<2*n;i++){
  v[3*i]=cx+(v[3*i]-cx)*0.55f;v[3*i+1]=cy+(v[3*i+1]-cy)*0.55f;
 }
 assert(!rw_rt6_analytic_cylinder::detect(v.data(),uint32_t(v.size()/3),indices.data(),uint32_t(indices.size())).valid);
}
int main(){
 for(uint32_t n:{3u,8u,32u,64u,128u,256u})testCylinder(n,37.f,-12.f);
 for(uint32_t n:{32u,128u})testCylinder(n,0.f,0.f);
 std::cout<<"[PASS] S19E analytic Z-cylinder recognition / frustum rejection\n";
}
