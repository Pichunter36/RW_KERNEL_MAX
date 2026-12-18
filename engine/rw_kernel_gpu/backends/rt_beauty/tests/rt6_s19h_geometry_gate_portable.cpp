#include <cmath>
#include <cstdio>
#include <cassert>
struct V { double x,y,z;};
static V operator-(V a,V b){return {a.x-b.x,a.y-b.y,a.z-b.z};}
static double dot(V a,V b){return a.x*b.x+a.y*b.y+a.z*b.z;}
static bool gate(V c,V n,V s,double viewZ,double threshold){
 const V d=s-c;
 return std::abs(dot(d,n)) < viewZ*threshold;
}
int main(){
 // With a triangle-plane normal, neighbors on the plane must be accepted;
 // with a tilted (smooth) normal the same neighbors may fail the binary gate.
 const V c{0,0,10}, neighbor{0.5,0,10};
 const V face{0,0,1};
 const V smooth{std::sin(0.2),0,std::cos(0.2)};
 assert(gate(c,face,neighbor,10,0.003));
 assert(!gate(c,smooth,neighbor,10,0.003));
 // Gate sensitivity is relative to ViewZ (A-trous perspective branch).
 assert(gate(c,smooth,neighbor,100,0.003));
 std::puts("[PASS] S19H geometry gate binary threshold / smooth-vs-face / viewZ sensitivity");
}
