// Exact installed pixel DXBC SHA256 5804b301e6717193eb7335f24acd4074219cb41b85c980f746e21171c75e27e5
static const TCHAR* GXukmiEyeWhiteProgram=
TEXT(R"OKSHADER(
precise float4 o0=0.0;
precise float4 r0=0.0;
precise float4 r1=0.0;
precise float4 r2=0.0;
precise float4 r3=0.0;
r0.xy=mad(v1.xy,cb0[5].xy,cb0[5].zw);
r0.xyzw=(Texture0.Sample(Sampler0,float2((r0.xy).x,lerp((r0.xy).y,1.0-(r0.xy).y,UVFlip)))).xyzw;
r0.w=(r0.w+asfloat(0xbf000000u));
r0.w=asfloat((r0.w<asfloat(0x00000000u))?0xffffffffu:0u);
if(asuint(r0.w)!=0u) clip(-1.0);
r1.xyzw=(-cb0[17].wxyz+float4(asfloat(0x3f800000u),asfloat(0x3f800000u),asfloat(0x3f800000u),asfloat(0x3f800000u)));
r1.xyz=mad(-r1.xxx,r1.yzw,float3(asfloat(0x3f800000u),asfloat(0x3f800000u),asfloat(0x3f800000u)));
r0.w=mad(cb0[17].w,asfloat(0x3f000000u),asfloat(0x3f000000u));
r1.w=(r0.w+r0.w);
r0.w=asfloat((asfloat(0x3f000000u)<r0.w)?0xffffffffu:0u);
r2.xyz=(r1.www*cb0[17].xyz);
r1.xyz=saturate(float3((asuint(r0.w)!=0u?r1.x:r2.x),(asuint(r0.w)!=0u?r1.y:r2.y),(asuint(r0.w)!=0u?r1.z:r2.z)));
r2.xyz=(-r1.xyz+float3(asfloat(0x3f800000u),asfloat(0x3f800000u),asfloat(0x3f800000u)));
r1.xyz=(r1.xyz*cb0[14].xyz);
r1.xyz=(r1.xyz+r1.xyz);
r3.xyz=(cb0[14].xyz+float3(asfloat(0xbf000000u),asfloat(0xbf000000u),asfloat(0xbf000000u)));
r3.xyz=mad(r3.xyz,float3(asfloat(0xc0000000u),asfloat(0xc0000000u),asfloat(0xc0000000u)),float3(asfloat(0x3f800000u),asfloat(0x3f800000u),asfloat(0x3f800000u)));
r2.xyz=mad(-r3.xyz,r2.xyz,float3(asfloat(0x3f800000u),asfloat(0x3f800000u),asfloat(0x3f800000u)));
r3.xyz=float3(asfloat((asfloat(0x3f000000u)<cb0[14].x)?0xffffffffu:0u),asfloat((asfloat(0x3f000000u)<cb0[14].y)?0xffffffffu:0u),asfloat((asfloat(0x3f000000u)<cb0[14].z)?0xffffffffu:0u));
r1.xyz=saturate(float3((asuint(r3.x)!=0u?r2.x:r1.x),(asuint(r3.y)!=0u?r2.y:r1.y),(asuint(r3.z)!=0u?r2.z:r1.z)));
r2.xyz=(r0.xyz*cb0[12].xyz);
r1.xyz=(r1.xyz*r2.xyz);
r0.xyz=mad(r0.xyz,cb0[12].xyz,-r1.xyz);
r0.w=dot(cb1[0].xyz,v4.xyz);
r2.xy=mad(r0.ww,cb0[9].xy,cb0[9].zw);
r2.xyzw=(Texture1.Sample(Sampler1,float2((r2.xy).x,lerp((r2.xy).y,1.0-(r2.xy).y,UVFlip)))).xyzw;
r0.xyz=mad(r2.xxx,r0.xyz,r1.xyz);
r1.xyz=mad(cb0[2].xyz,float3(asfloat(0x3f19999au),asfloat(0x3f19999au),asfloat(0x3f19999au)),cb0[13].xyz);
r1.xyz=max(r1.xyz,cb0[17].xyz);
o0.xyz=(r0.xyz*r1.xyz);
o0.w=asfloat(0x3f800000u);
return o0;
)OKSHADER")
;
